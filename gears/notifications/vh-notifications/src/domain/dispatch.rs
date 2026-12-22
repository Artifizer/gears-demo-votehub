//! From events to deliveries and mails.

use std::sync::Arc;

use chrono::{DateTime, TimeDelta, Utc};
use serde_json::{Map, Value, json};
use toolkit_canonical_errors::CanonicalError;
use toolkit_macros::domain_model;
use uuid::Uuid;
use vh_elections_sdk::models::Election;
use vh_notifications_sdk::models::{Delivery, DeliveryStatus, Webhook};
use vh_results_sdk::models::ElectionResults;

use super::mail::{Subject, Template};
use super::ports::{Effects, NewMessage, NotificationStore, Outgoing, Platform, Recorder};

/// Mails about something older are not sent: after an outage, or when mails are switched
/// on, nobody wants yesterday's.
const STALE: TimeDelta = TimeDelta::days(1);

/// What an event says.
#[domain_model]
#[derive(Debug, Clone)]
pub enum Fact {
    /// The election opened, closed or was released, with the event's own data.
    Lifecycle {
        /// GTS type of the event.
        event_type: String,
        /// Its data: totals only.
        data: Map<String, Value>,
        /// Whether the voting has ended with it.
        ended: bool,
    },
    /// A voter may vote.
    Invited {
        /// The voter.
        voter: Uuid,
        /// Title of the election.
        title: String,
        /// End of the voting.
        closes_at: DateTime<Utc>,
    },
    /// A voter may see the results.
    Released {
        /// The voter.
        voter: Uuid,
    },
}

/// An event about an election.
#[domain_model]
#[derive(Debug, Clone)]
pub struct Happened {
    /// Event id.
    pub event_id: Uuid,
    /// The election.
    pub election_id: Uuid,
    /// Its tenant.
    pub tenant_id: Uuid,
    /// When it happened.
    pub at: DateTime<Utc>,
    /// What happened.
    pub fact: Fact,
}

/// See the module.
#[domain_model]
pub struct Dispatcher {
    store: Arc<dyn NotificationStore>,
    platform: Arc<dyn Platform>,
    /// How long before the end voters are reminded; `None`: no mails.
    reminder_lead: Option<TimeDelta>,
}

impl Dispatcher {
    /// A dispatcher that plans mails when `reminder_lead` is given.
    #[must_use]
    pub fn new(
        store: Arc<dyn NotificationStore>,
        platform: Arc<dyn Platform>,
        reminder_lead: Option<TimeDelta>,
    ) -> Self {
        Self {
            store,
            platform,
            reminder_lead,
        }
    }

    /// Records what `happened` leads to; `false` when there is nothing, or it was recorded
    /// before.
    ///
    /// # Errors
    /// Another gear or the store failed: the event has to be handled again.
    pub async fn apply(
        &self,
        recorder: &dyn Recorder,
        happened: &Happened,
        now: DateTime<Utc>,
    ) -> Result<bool, CanonicalError> {
        let mut effects = Effects {
            event_id: happened.event_id,
            ..Effects::default()
        };
        match &happened.fact {
            Fact::Lifecycle {
                event_type,
                data,
                ended,
            } => {
                effects.ended = ended.then_some(happened.election_id);
                effects.deliveries = self.deliveries(happened, event_type, data, now).await?;
            }
            Fact::Invited {
                voter,
                title,
                closes_at,
            } => {
                if let Some(lead) = self.reminder_lead {
                    effects.messages =
                        invitations(happened, *voter, (title, *closes_at), lead, now);
                }
            }
            Fact::Released { voter } => {
                if self.reminder_lead.is_some() && now - happened.at < STALE {
                    effects.messages = self.release(happened, *voter, now).await?;
                }
            }
        }
        let is_idle = effects.deliveries.is_empty() && effects.messages.is_empty();
        if is_idle && effects.ended.is_none() {
            return Ok(false);
        }
        Ok(recorder.record(effects).await?)
    }

    /// One delivery for each webhook of the election's tenant, and of those above it, that
    /// asks for the event.
    async fn deliveries(
        &self,
        happened: &Happened,
        event_type: &str,
        data: &Map<String, Value>,
        now: DateTime<Utc>,
    ) -> Result<Vec<Outgoing>, CanonicalError> {
        let tenants = self.platform.lineage(happened.tenant_id).await?;
        let webhooks = self.store.listeners(&tenants, event_type).await?;
        if webhooks.is_empty() {
            return Ok(Vec::new());
        }
        let mut data = data.clone();
        if let Some(election) = self.platform.election(happened.election_id).await? {
            data.insert("title".to_owned(), json!(election.title));
            data.insert("kind".to_owned(), json!(election.kind));
            if event_type == vh_elections_sdk::gts::events::RELEASED {
                let results = self.platform.results(happened.election_id).await?;
                data.insert("results".to_owned(), summary(&election, &results));
            }
        }
        let body = json!({
            "id": happened.event_id,
            "type": event_type,
            "occurred_at": happened.at,
            "tenant_id": happened.tenant_id,
            "test": false,
            "data": data,
        })
        .to_string();
        let outgoing = webhooks.iter().map(|webhook| Outgoing {
            delivery: Delivery {
                election_id: Some(happened.election_id),
                next_attempt_at: Some(now),
                ..delivery(webhook, event_type, happened.event_id, now)
            },
            body: body.clone(),
        });
        Ok(outgoing.collect())
    }

    async fn release(
        &self,
        happened: &Happened,
        voter: Uuid,
        now: DateTime<Utc>,
    ) -> Result<Vec<NewMessage>, CanonicalError> {
        let election = self.platform.election(happened.election_id).await?;
        let message = election.map(|election| NewMessage {
            owner_tenant_id: happened.tenant_id,
            recipient_id: voter,
            about: Subject {
                template: Template::Released,
                election_id: election.id,
                title: election.title,
                closes_at: election.closes_at,
            },
            due_at: now,
        });
        Ok(message.into_iter().collect())
    }
}

/// A delivery to `webhook` that has not been tried.
#[must_use]
pub fn delivery(
    webhook: &Webhook,
    event_type: &str,
    event_id: Uuid,
    now: DateTime<Utc>,
) -> Delivery {
    Delivery {
        id: Uuid::new_v4(),
        owner_tenant_id: webhook.owner_tenant_id,
        webhook_id: webhook.id,
        webhook_name: webhook.name.clone(),
        event_type: event_type.to_owned(),
        event_id,
        election_id: None,
        test: false,
        status: DeliveryStatus::Pending,
        attempts: 0,
        response_status: None,
        last_attempt_at: None,
        next_attempt_at: None,
        history: Vec::new(),
        created_at: now,
    }
}

/// The invitation, and a reminder when there is time for one.
fn invitations(
    happened: &Happened,
    voter: Uuid,
    (title, closes_at): (&str, DateTime<Utc>),
    lead: TimeDelta,
    now: DateTime<Utc>,
) -> Vec<NewMessage> {
    if closes_at <= now || now - happened.at >= STALE {
        return Vec::new();
    }
    let message = |template, due_at| NewMessage {
        owner_tenant_id: happened.tenant_id,
        recipient_id: voter,
        about: Subject {
            template,
            election_id: happened.election_id,
            title: title.to_owned(),
            closes_at,
        },
        due_at,
    };
    let mut messages = vec![message(Template::Invitation, now)];
    let remind_at = closes_at - lead;
    if remind_at > now {
        messages.push(message(Template::Reminder, remind_at));
    }
    messages
}

/// The results as a webhook gets them: sums per option, or none when so few secret ballots
/// were cast that they would show who chose what (VH-INT-005).
fn summary(election: &Election, results: &ElectionResults) -> Value {
    let questions = results.questions.iter().filter_map(|tally| {
        let question = election
            .questions
            .iter()
            .find(|q| q.id == tally.question_id)?;
        let of = |kind: &str, option: Uuid| {
            let values = tally.outcome.get(kind)?;
            values.get(option.to_string()).cloned()
        };
        let options = question.options.iter().map(|option| {
            let mut entry = json!({
                "option_id": option.id,
                "label": option.label,
                "count": of("counts", option.id).unwrap_or(json!(0)),
            });
            if let Some(average) = of("averages", option.id) {
                entry["average"] = average;
            }
            entry
        });
        Some(json!({
            "question_id": question.id,
            "title": question.title,
            "options": options.collect::<Vec<_>>(),
        }))
    });
    json!({
        "suppressed": results.suppressed,
        "questions": questions.collect::<Vec<_>>(),
    })
}

#[cfg(test)]
#[path = "dispatch_tests.rs"]
mod dispatch_tests;
