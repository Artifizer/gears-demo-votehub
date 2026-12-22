//! Sends what is due: webhook deliveries (VH-INT-001…005) and mails (VH-NOT-002).
//!
//! A server takes a delivery or message for a while before it sends it, so two servers do
//! not send the same one; one that stops in between leaves it to be sent again. Receivers
//! therefore see an event at least once and tell repetitions by its id.

use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;
use std::time::Duration;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use chrono::{DateTime, TimeDelta, Utc};
use futures_util::{StreamExt, stream};
use hmac::{Hmac, KeyInit, Mac};
use sha2::Sha256;
use tokio::time::Instant;
use toolkit_canonical_errors::CanonicalError;
use toolkit_macros::domain_model;
use toolkit_security::AccessScope;
use uuid::Uuid;
use vh_notifications_sdk::models::{Attempt, Delivery, DeliveryStatus, Webhook};

use super::mail::{self, Template};
use super::ports::{
    Contact, DueDelivery, DueMessage, MailError, Mailer, MessageOutcome, NotificationStore,
    Outbound, Outgoing, Platform, Request, Secrets,
};
use super::rate::RateLimit;

/// How long a delivery or message belongs to the server that took it: longer than an
/// attempt can last.
const LEASE: TimeDelta = TimeDelta::minutes(2);
/// Deliveries or messages looked at in one go.
const BATCH: u64 = 50;
/// Endpoints called at the same time: a slow one does not hold up the others.
const PARALLEL: usize = 8;

/// The outside world.
#[domain_model]
pub struct Channels {
    /// The other gears.
    pub platform: Arc<dyn Platform>,
    /// Signing secrets.
    pub secrets: Arc<dyn Secrets>,
    /// Webhook endpoints.
    pub outbound: Arc<dyn Outbound>,
    /// The mail relay, if there is one.
    pub mailer: Option<Arc<dyn Mailer>>,
}

/// See the module.
#[domain_model]
pub struct Sender {
    store: Arc<dyn NotificationStore>,
    channels: Channels,
    limit: RateLimit,
    retry_delays: Vec<Duration>,
    web_url: String,
}

impl Sender {
    /// A sender that repeats a failed attempt after each of `retry_delays` and lets a
    /// tenant cause `per_minute` webhook requests a minute.
    #[must_use]
    pub fn new(
        store: Arc<dyn NotificationStore>,
        channels: Channels,
        retry_delays: Vec<Duration>,
        per_minute: u32,
        web_url: String,
    ) -> Self {
        Self {
            store,
            channels,
            limit: RateLimit::new(per_minute),
            retry_delays,
            web_url,
        }
    }

    /// Makes the due deliveries; `true` when there may be more of them.
    ///
    /// # Errors
    /// The store failed.
    pub async fn deliver_due(&self, now: DateTime<Utc>) -> Result<bool, CanonicalError> {
        let due = self.store.due_deliveries(now, BATCH).await?;
        let is_full = due.len() as u64 == BATCH;
        let made: Vec<Result<(), CanonicalError>> = stream::iter(due)
            .map(|entry| self.deliver(entry, now))
            .buffer_unordered(PARALLEL)
            .collect()
            .await;
        made.into_iter().collect::<Result<(), _>>()?;
        Ok(is_full)
    }

    async fn deliver(&self, due: DueDelivery, now: DateTime<Utc>) -> Result<(), CanonicalError> {
        let Outgoing { delivery, body } = due.outgoing;
        // A tenant above its limit waits, without losing an attempt.
        let wait = self.limit.take(delivery.owner_tenant_id).err();
        let until = Utc::now().max(now) + wait.map_or(LEASE, delta);
        let is_claimed = self
            .store
            .claim_delivery(delivery.id, due.revision, until)
            .await?;
        if is_claimed && wait.is_none() {
            self.attempt(delivery, body).await?;
        }
        Ok(())
    }

    /// Makes a delivery that was just stored for the caller.
    ///
    /// # Errors
    /// The tenant's limit is used up: how long to wait; or the store failed.
    pub async fn deliver_now(
        &self,
        outgoing: Outgoing,
        now: DateTime<Utc>,
    ) -> Result<Result<Delivery, Duration>, CanonicalError> {
        if let Err(wait) = self.limit.take(outgoing.delivery.owner_tenant_id) {
            return Ok(Err(wait));
        }
        let mut outgoing = outgoing;
        outgoing.delivery.next_attempt_at = Some(now + LEASE);
        self.store.insert_delivery(&outgoing).await?;
        self.attempt(outgoing.delivery, outgoing.body).await.map(Ok)
    }

    /// One attempt, with the endpoint and the secret as they are now: a changed secret
    /// counts from the next attempt on.
    async fn attempt(
        &self,
        mut delivery: Delivery,
        body: String,
    ) -> Result<Delivery, CanonicalError> {
        let webhook = self
            .store
            .webhook(&AccessScope::allow_all(), delivery.webhook_id)
            .await?
            .map(|stored| stored.webhook)
            .filter(|webhook| webhook.enabled || delivery.test);
        delivery.next_attempt_at = None;
        let Some(webhook) = webhook else {
            // Deleted or switched off since the event: it is over without an attempt.
            delivery.status = DeliveryStatus::Failed;
            self.store.finish_delivery(&delivery).await?;
            return Ok(delivery);
        };
        let at = Utc::now();
        let started = Instant::now();
        let answer = self.send(&webhook, &delivery, body, at).await;
        let duration = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
        delivery.attempts += 1;
        delivery.last_attempt_at = Some(at);
        delivery.response_status = answer.as_ref().ok().copied();
        let is_done = matches!(answer, Ok(200..=299));
        delivery.history.push(Attempt {
            at,
            response_status: delivery.response_status,
            error: answer.err(),
            duration_ms: duration,
        });
        let next = self.next_attempt(delivery.attempts).filter(|_| {
            // Whoever presses the test button looks at the answer.
            !is_done && !delivery.test
        });
        delivery.next_attempt_at = next;
        delivery.status = match (is_done, next) {
            (true, _) => DeliveryStatus::Delivered,
            (false, Some(_)) => DeliveryStatus::Pending,
            (false, None) => DeliveryStatus::Failed,
        };
        self.store.finish_delivery(&delivery).await?;
        Ok(delivery)
    }

    async fn send(
        &self,
        webhook: &Webhook,
        delivery: &Delivery,
        body: String,
        at: DateTime<Utc>,
    ) -> Result<u16, String> {
        let secret = match self.channels.secrets.get(webhook).await {
            Ok(Some(secret)) => secret,
            Ok(None) => return Err("the signing secret is gone: set a new one".to_owned()),
            Err(err) => {
                tracing::warn!(webhook_id = %webhook.id, error = %err, "no signing secret");
                return Err("the signing secret could not be read".to_owned());
            }
        };
        let id = delivery.event_id.to_string();
        let timestamp = at.timestamp().to_string();
        let signature = signature(&secret, &id, &timestamp, &body);
        let headers = vec![
            ("webhook-id", id),
            ("webhook-timestamp", timestamp),
            ("webhook-signature", signature),
        ];
        let request = Request {
            url: webhook.url.clone(),
            headers,
            body,
        };
        self.channels.outbound.post(request).await
    }

    /// When to try again after `attempts` failed ones; `None`: no more.
    fn next_attempt(&self, attempts: u32) -> Option<DateTime<Utc>> {
        let index = usize::try_from(attempts).ok()?.checked_sub(1)?;
        let delay = self.retry_delays.get(index)?;
        Some(Utc::now() + delta(*delay))
    }

    /// Sends the due mails; `true` when there may be more of them.
    ///
    /// # Errors
    /// The store or the user directory failed.
    pub async fn mail_due(&self, now: DateTime<Utc>) -> Result<bool, CanonicalError> {
        let Some(mailer) = &self.channels.mailer else {
            return Ok(false);
        };
        let due = self.store.due_messages(now, BATCH).await?;
        let is_full = due.len() as u64 == BATCH;
        let mut recipients: BTreeMap<Uuid, Vec<Uuid>> = BTreeMap::new();
        for entry in &due {
            let of_tenant = recipients.entry(entry.message.owner_tenant_id);
            of_tenant.or_default().push(entry.message.recipient_id);
        }
        let mut contacts: HashMap<Uuid, Contact> = HashMap::new();
        for (tenant_id, users) in recipients {
            contacts.extend(self.channels.platform.contacts(tenant_id, &users).await?);
        }
        for entry in due {
            let until = Utc::now().max(now) + LEASE;
            if !self
                .store
                .claim_message(entry.id, entry.revision, until)
                .await?
            {
                continue;
            }
            let contact = contacts.get(&entry.message.recipient_id);
            let sent = self.mail(mailer.as_ref(), &entry, contact, now).await;
            let outcome = self.mail_outcome(entry.attempts + 1, sent);
            self.store.finish_message(entry.id, &outcome).await?;
        }
        Ok(is_full)
    }

    async fn mail(
        &self,
        mailer: &dyn Mailer,
        entry: &DueMessage,
        contact: Option<&Contact>,
        now: DateTime<Utc>,
    ) -> Result<(), MailError> {
        let never = |reason: &str| {
            Err(MailError {
                reason: reason.to_owned(),
                permanent: true,
            })
        };
        let about = &entry.message.about;
        if about.template != Template::Released && about.closes_at <= now {
            return never("the voting has ended");
        }
        let Some(contact) = contact.filter(|c| mail::is_address(&c.email)) else {
            return never("the user has no mail address");
        };
        let mail = mail::compose(about, &contact.email, &contact.name, &self.web_url);
        mailer.send(&mail).await
    }

    fn mail_outcome(&self, attempts: u32, sent: Result<(), MailError>) -> MessageOutcome {
        let next = match &sent {
            Err(err) if !err.permanent => self.next_attempt(attempts),
            _ => None,
        };
        let status = match (&sent, next) {
            (Ok(()), _) => DeliveryStatus::Delivered,
            (Err(_), Some(_)) => DeliveryStatus::Pending,
            (Err(_), None) => DeliveryStatus::Failed,
        };
        let sent_at = sent.is_ok().then(Utc::now);
        MessageOutcome {
            status,
            attempts,
            error: sent.err().map(|err| err.reason),
            due_at: next,
            sent_at,
        }
    }
}

fn delta(duration: Duration) -> TimeDelta {
    TimeDelta::from_std(duration).unwrap_or(TimeDelta::MAX)
}

/// `v1,` and the base64 HMAC-SHA-256 of `id.timestamp.body` under the webhook's secret: the
/// scheme of standardwebhooks.com, with the secret taken as it was typed.
#[must_use]
pub fn signature(secret: &[u8], id: &str, timestamp: &str, body: &str) -> String {
    // HMAC takes keys of every length.
    let Ok(mut mac) = Hmac::<Sha256>::new_from_slice(secret) else {
        return String::new();
    };
    mac.update(format!("{id}.{timestamp}.{body}").as_bytes());
    format!("v1,{}", STANDARD.encode(mac.finalize().into_bytes()))
}

#[cfg(test)]
#[path = "sending_tests.rs"]
mod sending_tests;
