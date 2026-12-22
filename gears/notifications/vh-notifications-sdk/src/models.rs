//! Models of the Notification Manager contract (DESIGN §7.4).
//!
//! Field names are the JSON names; timestamps are RFC 3339 UTC.

use std::fmt;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

/// A webhook: VoteHub events delivered to a tenant's endpoint, signed with a secret.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct Webhook {
    /// Webhook id.
    pub id: Uuid,
    /// Tenant that owns the webhook.
    pub owner_tenant_id: Uuid,
    /// Name people know it by.
    pub name: String,
    /// HTTPS endpoint.
    pub url: String,
    /// Event types delivered (GTS event type ids), of elections of the tenant and of the
    /// tenants below it.
    pub event_types: Vec<String>,
    /// Whether deliveries are made.
    pub enabled: bool,
    /// Reference of the signing secret in the credential store; never the secret.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub credential_ref: Option<String>,
    /// When it was created.
    pub created_at: DateTime<Utc>,
}

/// A webhook to create. `Debug` hides the secret.
#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct NewWebhook {
    /// Tenant that owns the webhook; the caller's own when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner_tenant_id: Option<Uuid>,
    /// Name people know it by.
    pub name: String,
    /// HTTPS endpoint.
    pub url: String,
    /// Event types to deliver.
    pub event_types: Vec<String>,
    /// Signing secret (write-only), known to the endpoint too: at least 16 characters.
    pub secret: String,
}

impl fmt::Debug for NewWebhook {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("NewWebhook")
            .field("owner_tenant_id", &self.owner_tenant_id)
            .field("name", &self.name)
            .field("url", &self.url)
            .field("event_types", &self.event_types)
            .field("secret", &"<redacted>")
            .finish()
    }
}

/// Changes to a webhook; absent fields stay. `Debug` hides the secret.
#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct WebhookPatch {
    /// New name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// New endpoint.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    /// New event types.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub event_types: Option<Vec<String>>,
    /// Enable or disable deliveries.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enabled: Option<bool>,
    /// New signing secret (write-only).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub secret: Option<String>,
}

impl fmt::Debug for WebhookPatch {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("WebhookPatch")
            .field("name", &self.name)
            .field("url", &self.url)
            .field("event_types", &self.event_types)
            .field("enabled", &self.enabled)
            .field("secret", &self.secret.as_ref().map(|_| "<redacted>"))
            .finish()
    }
}

/// One page of webhooks.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct WebhookPage {
    /// Webhooks of this page.
    pub items: Vec<Webhook>,
    /// Cursor of the next page.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_cursor: Option<String>,
}

/// Outcome of a delivery attempt.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum DeliveryStatus {
    /// Waiting for (another) attempt.
    Pending,
    /// The endpoint answered 2xx.
    Delivered,
    /// Retries exhausted.
    Failed,
}

/// One attempt to deliver.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct Attempt {
    /// When it was made.
    pub at: DateTime<Utc>,
    /// The HTTP status the endpoint answered with.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub response_status: Option<u16>,
    /// Why there was no answer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    /// How long it took.
    pub duration_ms: u64,
}

/// A webhook delivery (also the answer of a test delivery).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct Delivery {
    /// Delivery id.
    pub id: Uuid,
    /// Tenant that owns the webhook.
    pub owner_tenant_id: Uuid,
    /// Webhook id; the webhook may be deleted since.
    pub webhook_id: Uuid,
    /// Name of the webhook when the event happened.
    pub webhook_name: String,
    /// Event type delivered.
    pub event_type: String,
    /// Event id (deliveries are keyed by it).
    pub event_id: Uuid,
    /// Election the event is about; none for a test.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub election_id: Option<Uuid>,
    /// Whether an administrator asked for it with the test action.
    pub test: bool,
    /// Outcome.
    pub status: DeliveryStatus,
    /// Attempts made.
    pub attempts: u32,
    /// HTTP status of the last attempt.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub response_status: Option<u16>,
    /// When the last attempt was made.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_attempt_at: Option<DateTime<Utc>>,
    /// When the next attempt is due, while it is pending.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_attempt_at: Option<DateTime<Utc>>,
    /// Every attempt, the first one first.
    pub history: Vec<Attempt>,
    /// When the event reached Notification Manager.
    pub created_at: DateTime<Utc>,
}

/// One page of deliveries.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct DeliveryPage {
    /// Deliveries of this page.
    pub items: Vec<Delivery>,
    /// Cursor of the next page.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_cursor: Option<String>,
}

/// A message sent to a user (invitation, reminder, results released).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct Message {
    /// Message id.
    pub id: Uuid,
    /// Tenant of the election.
    pub owner_tenant_id: Uuid,
    /// Recipient user id.
    pub recipient_id: Uuid,
    /// Channel, `email` today.
    pub channel: String,
    /// Template name, for example `invitation`.
    pub template: String,
    /// Election the message is about, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub election_id: Option<Uuid>,
    /// Outcome.
    pub status: DeliveryStatus,
    /// Why the last attempt failed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    /// When it is due, while it is pending: a reminder waits for the end of the voting.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub due_at: Option<DateTime<Utc>>,
    /// When it was sent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sent_at: Option<DateTime<Utc>>,
}

/// One page of messages.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct MessagePage {
    /// Messages of this page.
    pub items: Vec<Message>,
    /// Cursor of the next page.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_cursor: Option<String>,
}

/// List query (`OData` `$filter` / `$orderby`, cursor paging).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, toolkit::QueryParams)]
pub struct ListQuery {
    /// `OData` filter, for example `status eq 'failed'`.
    #[serde(rename = "$filter", default, skip_serializing_if = "Option::is_none")]
    pub filter: Option<String>,
    /// `OData` order, for example `last_attempt_at desc`.
    #[serde(rename = "$orderby", default, skip_serializing_if = "Option::is_none")]
    pub orderby: Option<String>,
    /// Page size.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<u64>,
    /// `next_cursor` of the previous page.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cursor: Option<String>,
}

// `OperationBuilder` accepts only DTOs marked as API DTOs; the derives above do the
// work, these are tag traits.
mod api_dto_markers {
    use toolkit::api::api_dto::{RequestApiDto, ResponseApiDto};

    use super::{
        Delivery, DeliveryPage, ListQuery, MessagePage, NewWebhook, Webhook, WebhookPage,
        WebhookPatch,
    };

    impl RequestApiDto for NewWebhook {}
    impl RequestApiDto for WebhookPatch {}
    impl RequestApiDto for ListQuery {}
    impl ResponseApiDto for Webhook {}
    impl ResponseApiDto for WebhookPage {}
    impl ResponseApiDto for Delivery {}
    impl ResponseApiDto for DeliveryPage {}
    impl ResponseApiDto for MessagePage {}
}

#[cfg(test)]
mod tests {
    use super::{NewWebhook, WebhookPatch};

    #[test]
    fn debug_hides_the_secret() {
        let new = NewWebhook {
            secret: "s3cr3t".to_owned(),
            ..NewWebhook::default()
        };
        let patch = WebhookPatch {
            secret: Some("s3cr3t".to_owned()),
            ..WebhookPatch::default()
        };
        assert!(!format!("{new:?}{patch:?}").contains("s3cr3t"));
    }
}
