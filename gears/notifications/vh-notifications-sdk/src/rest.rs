//! REST projection of [`NotificationsApi`] under `/cf/notifications/v1` (DESIGN §12).
//!
//! `POST /webhooks/{id}:test` is a custom method the linked router cannot serve as
//! declared (gears-rust#4463, see `vh_elections_sdk::rest`), so it is
//! `#[server_manual]`: the gear serves it on `POST /webhooks/{id}` and splits the
//! suffix; the generated client still calls `…/{id}:test`.

use toolkit_canonical_errors::CanonicalError;
use toolkit_security::SecurityContext;
use uuid::Uuid;

use crate::contract::NotificationsApi;
use crate::models::{
    Delivery, DeliveryPage, ListQuery, MessagePage, NewWebhook, Webhook, WebhookPage, WebhookPatch,
};

/// HTTP projection of [`NotificationsApi`].
#[toolkit::rest_contract(
    base_path = "/notifications/v1",
    visibility = "exposed",
    require_full_coverage
)]
pub trait NotificationsApiRest: NotificationsApi {
    #[get("/webhooks")]
    #[retryable]
    async fn list_webhooks(
        &self,
        ctx: SecurityContext,
        query: ListQuery,
    ) -> Result<WebhookPage, CanonicalError>;

    #[post("/webhooks")]
    async fn create_webhook(
        &self,
        ctx: SecurityContext,
        webhook: NewWebhook,
    ) -> Result<Webhook, CanonicalError>;

    #[get("/webhooks/{id}")]
    #[retryable]
    async fn get_webhook(&self, ctx: SecurityContext, id: Uuid) -> Result<Webhook, CanonicalError>;

    #[patch("/webhooks/{id}")]
    async fn update_webhook(
        &self,
        ctx: SecurityContext,
        id: Uuid,
        patch: WebhookPatch,
    ) -> Result<Webhook, CanonicalError>;

    #[delete("/webhooks/{id}")]
    async fn delete_webhook(&self, ctx: SecurityContext, id: Uuid) -> Result<(), CanonicalError>;

    #[post("/webhooks/{id}:test")]
    #[server_manual]
    async fn test_webhook(
        &self,
        ctx: SecurityContext,
        id: Uuid,
    ) -> Result<Delivery, CanonicalError>;

    #[get("/deliveries")]
    #[retryable]
    async fn list_deliveries(
        &self,
        ctx: SecurityContext,
        query: ListQuery,
    ) -> Result<DeliveryPage, CanonicalError>;

    #[get("/messages")]
    #[retryable]
    async fn list_messages(
        &self,
        ctx: SecurityContext,
        query: ListQuery,
    ) -> Result<MessagePage, CanonicalError>;
}
