//! What the domain needs from storage, the other gears, `CredStore` and the network.

use std::collections::HashMap;

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use toolkit_canonical_errors::CanonicalError;
use toolkit_macros::domain_model;
use toolkit_security::AccessScope;
use uuid::Uuid;
use vh_elections_sdk::models::Election;
use vh_notifications_sdk::models::{
    Delivery, DeliveryPage, DeliveryStatus, ListQuery, MessagePage, Webhook, WebhookPage,
};
use vh_results_sdk::models::ElectionResults;

use super::mail::{Mail, Subject};

/// Why the store could not answer.
#[domain_model]
#[derive(Debug)]
pub enum StoreError {
    /// The caller's list query is invalid.
    Query(CanonicalError),
    /// The database failed.
    Failed(String),
}

impl From<StoreError> for CanonicalError {
    fn from(err: StoreError) -> Self {
        match err {
            StoreError::Query(err) => err,
            StoreError::Failed(err) => {
                Self::internal(format!("notification store: {err}")).create()
            }
        }
    }
}

/// A webhook as stored.
#[domain_model]
#[derive(Debug, Clone)]
pub struct Stored {
    /// The webhook.
    pub webhook: Webhook,
    /// Counts the changes; a write names the revision it was made from.
    pub revision: i64,
}

/// A delivery with the body it sends.
#[domain_model]
#[derive(Debug, Clone)]
pub struct Outgoing {
    /// The delivery.
    pub delivery: Delivery,
    /// The JSON body, the same at every attempt.
    pub body: String,
}

/// A mail to send to a user.
#[domain_model]
#[derive(Debug, Clone)]
pub struct NewMessage {
    /// Tenant of the election.
    pub owner_tenant_id: Uuid,
    /// The user.
    pub recipient_id: Uuid,
    /// What the mail is about.
    pub about: Subject,
    /// When it is sent.
    pub due_at: DateTime<Utc>,
}

/// What an event leads to, written once with its id.
#[domain_model]
#[derive(Debug, Clone, Default)]
pub struct Effects {
    /// The event.
    pub event_id: Uuid,
    /// Webhook deliveries.
    pub deliveries: Vec<Outgoing>,
    /// Mails.
    pub messages: Vec<NewMessage>,
    /// The election whose voting has ended: mails that ask to vote are dropped.
    pub ended: Option<Uuid>,
}

/// Writes effects, together with whatever the caller adds to the transaction.
#[async_trait]
pub trait Recorder: Send + Sync {
    /// `false` when the event was handled before; then nothing is written.
    async fn record(&self, effects: Effects) -> Result<bool, StoreError>;
}

/// A due delivery and the revision to claim it with.
#[domain_model]
#[derive(Debug, Clone)]
pub struct DueDelivery {
    /// The delivery.
    pub outgoing: Outgoing,
    /// See [`Stored::revision`].
    pub revision: i64,
}

/// A due message and the revision to claim it with.
#[domain_model]
#[derive(Debug, Clone)]
pub struct DueMessage {
    /// Message id.
    pub id: Uuid,
    /// The message.
    pub message: NewMessage,
    /// Attempts made.
    pub attempts: u32,
    /// See [`Stored::revision`].
    pub revision: i64,
}

/// What came of an attempt to send a message.
#[domain_model]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MessageOutcome {
    /// `Pending`: it is tried again at `due_at`.
    pub status: DeliveryStatus,
    /// Attempts made.
    pub attempts: u32,
    /// Why it was not sent.
    pub error: Option<String>,
    /// When the next attempt is due.
    pub due_at: Option<DateTime<Utc>>,
    /// When it was sent.
    pub sent_at: Option<DateTime<Utc>>,
}

/// Webhooks, deliveries and messages.
#[async_trait]
pub trait NotificationStore: Send + Sync {
    /// Webhooks within `scope`.
    async fn webhooks(
        &self,
        scope: &AccessScope,
        query: &ListQuery,
    ) -> Result<WebhookPage, StoreError>;
    /// One webhook within `scope`.
    async fn webhook(&self, scope: &AccessScope, id: Uuid) -> Result<Option<Stored>, StoreError>;
    /// Stores a new webhook.
    async fn insert_webhook(
        &self,
        scope: &AccessScope,
        webhook: &Webhook,
    ) -> Result<(), StoreError>;
    /// Stores a changed webhook; `false` when it changed since `revision`. `admin_edit` is
    /// the key of the edit when a product administrator makes it.
    async fn update_webhook(
        &self,
        scope: &AccessScope,
        webhook: &Webhook,
        revision: i64,
        admin_edit: Option<Uuid>,
    ) -> Result<bool, StoreError>;
    /// Deletes a webhook; its deliveries stay.
    async fn delete_webhook(&self, scope: &AccessScope, id: Uuid) -> Result<(), StoreError>;
    /// Enabled webhooks of `tenants` that ask for `event_type`.
    async fn listeners(
        &self,
        tenants: &[Uuid],
        event_type: &str,
    ) -> Result<Vec<Webhook>, StoreError>;

    /// Deliveries within `scope`.
    async fn deliveries(
        &self,
        scope: &AccessScope,
        query: &ListQuery,
    ) -> Result<DeliveryPage, StoreError>;
    /// Stores a delivery no event asked for.
    async fn insert_delivery(&self, outgoing: &Outgoing) -> Result<(), StoreError>;
    /// Pending deliveries due at `now`, the oldest first.
    async fn due_deliveries(
        &self,
        now: DateTime<Utc>,
        limit: u64,
    ) -> Result<Vec<DueDelivery>, StoreError>;
    /// Takes a delivery until `until`; `false` when another server was faster.
    async fn claim_delivery(
        &self,
        id: Uuid,
        revision: i64,
        until: DateTime<Utc>,
    ) -> Result<bool, StoreError>;
    /// Stores the outcome of an attempt.
    async fn finish_delivery(&self, delivery: &Delivery) -> Result<(), StoreError>;

    /// Messages within `scope`.
    async fn messages(
        &self,
        scope: &AccessScope,
        query: &ListQuery,
    ) -> Result<MessagePage, StoreError>;
    /// Pending messages due at `now`, the oldest first.
    async fn due_messages(
        &self,
        now: DateTime<Utc>,
        limit: u64,
    ) -> Result<Vec<DueMessage>, StoreError>;
    /// Takes a message until `until`; `false` when another server was faster.
    async fn claim_message(
        &self,
        id: Uuid,
        revision: i64,
        until: DateTime<Utc>,
    ) -> Result<bool, StoreError>;
    /// Stores the outcome of an attempt.
    async fn finish_message(&self, id: Uuid, outcome: &MessageOutcome) -> Result<(), StoreError>;
}

/// Where a user is written to.
#[domain_model]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Contact {
    /// Mail address.
    pub email: String,
    /// How the user is addressed.
    pub name: String,
}

/// The other gears, asked with the gear's own identity.
#[async_trait]
pub trait Platform: Send + Sync {
    /// The tenant and those above it, up to its organization.
    async fn lineage(&self, tenant_id: Uuid) -> Result<Vec<Uuid>, CanonicalError>;
    /// The users among `ids` with a mail address, looked for in the organization of the
    /// tenant.
    async fn contacts(
        &self,
        tenant_id: Uuid,
        ids: &[Uuid],
    ) -> Result<HashMap<Uuid, Contact>, CanonicalError>;
    /// An election.
    async fn election(&self, id: Uuid) -> Result<Option<Election>, CanonicalError>;
    /// The counted results of an election.
    async fn results(&self, id: Uuid) -> Result<ElectionResults, CanonicalError>;
}

/// The signing secrets of webhooks, each kept under its webhook's tenant.
#[async_trait]
pub trait Secrets: Send + Sync {
    /// Stores or replaces a secret.
    async fn put(&self, webhook: &Webhook, secret: String) -> Result<(), CanonicalError>;
    /// The secret as it is now.
    async fn get(&self, webhook: &Webhook) -> Result<Option<Vec<u8>>, CanonicalError>;
    /// Forgets a secret.
    async fn delete(&self, webhook: &Webhook) -> Result<(), CanonicalError>;
}

/// A signed request.
#[domain_model]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    /// The endpoint.
    pub url: String,
    /// Header names and values.
    pub headers: Vec<(&'static str, String)>,
    /// The JSON body.
    pub body: String,
}

/// Calls webhook endpoints.
#[async_trait]
pub trait Outbound: Send + Sync {
    /// The HTTP status of the answer, or why there is none, in words fit for the
    /// delivery history.
    async fn post(&self, request: Request) -> Result<u16, String>;
}

/// Why a mail was not taken.
#[domain_model]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MailError {
    /// What the relay said, or what is wrong with it.
    pub reason: String,
    /// Whether another attempt would end the same way.
    pub permanent: bool,
}

/// Gives mails to the relay.
#[async_trait]
pub trait Mailer: Send + Sync {
    /// Returns once the relay has taken the mail over.
    async fn send(&self, mail: &Mail) -> Result<(), MailError>;
}
