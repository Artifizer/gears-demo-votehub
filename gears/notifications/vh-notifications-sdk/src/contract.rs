//! `NotificationsApi`: the Notification Manager contract.
//!
//! Every method takes the caller's `SecurityContext`; the implementation asks the PDP
//! before it reads or writes (docs/arch/authorization.md §4).

use toolkit_canonical_errors::CanonicalError;
use toolkit_security::SecurityContext;
use uuid::Uuid;

use crate::models::{
    Delivery, DeliveryPage, ListQuery, MessagePage, NewWebhook, Webhook, WebhookPage, WebhookPatch,
};

/// Notification Manager: webhooks, their deliveries, and sent messages (DESIGN §7.4).
#[toolkit::contract(gear = "notifications", version = "v1")]
pub trait NotificationsApi: Send + Sync {
    /// Lists the tenant's webhooks. PEP: webhook `list`.
    ///
    /// # Errors
    /// `PermissionDenied`, `Unimplemented`.
    #[idempotency(SafeRead)]
    async fn list_webhooks(
        &self,
        ctx: SecurityContext,
        query: ListQuery,
    ) -> Result<WebhookPage, CanonicalError>;

    /// Creates a webhook; the secret goes to the credential store. PEP: webhook
    /// `configure`.
    ///
    /// # Errors
    /// `InvalidArgument` (URL, event types), `PermissionDenied`, `Unimplemented`.
    #[idempotency(NonIdempotentWrite)]
    async fn create_webhook(
        &self,
        ctx: SecurityContext,
        webhook: NewWebhook,
    ) -> Result<Webhook, CanonicalError>;

    /// Reads a webhook. PEP: webhook `get`.
    ///
    /// # Errors
    /// `NotFound`, `PermissionDenied`, `Unimplemented`.
    #[idempotency(SafeRead)]
    async fn get_webhook(&self, ctx: SecurityContext, id: Uuid) -> Result<Webhook, CanonicalError>;

    /// Changes a webhook. PEP: webhook `configure`.
    ///
    /// # Errors
    /// `NotFound`, `InvalidArgument`, `PermissionDenied`, `Unimplemented`.
    #[idempotency(IdempotentWrite)]
    async fn update_webhook(
        &self,
        ctx: SecurityContext,
        id: Uuid,
        patch: WebhookPatch,
    ) -> Result<Webhook, CanonicalError>;

    /// Deletes a webhook and its secret. PEP: webhook `configure`.
    ///
    /// # Errors
    /// `NotFound`, `PermissionDenied`, `Unimplemented`.
    #[idempotency(IdempotentWrite)]
    async fn delete_webhook(&self, ctx: SecurityContext, id: Uuid) -> Result<(), CanonicalError>;

    /// Sends a signed test event now. PEP: webhook `configure`.
    ///
    /// # Errors
    /// `NotFound`, `PermissionDenied`, `Unimplemented`.
    #[idempotency(NonIdempotentWrite)]
    async fn test_webhook(
        &self,
        ctx: SecurityContext,
        id: Uuid,
    ) -> Result<Delivery, CanonicalError>;

    /// Lists webhook deliveries. PEP: delivery `list`.
    ///
    /// # Errors
    /// `PermissionDenied`, `Unimplemented`.
    #[idempotency(SafeRead)]
    async fn list_deliveries(
        &self,
        ctx: SecurityContext,
        query: ListQuery,
    ) -> Result<DeliveryPage, CanonicalError>;

    /// Lists sent messages. PEP: message `list`.
    ///
    /// # Errors
    /// `PermissionDenied`, `Unimplemented`.
    #[idempotency(SafeRead)]
    async fn list_messages(
        &self,
        ctx: SecurityContext,
        query: ListQuery,
    ) -> Result<MessagePage, CanonicalError>;
}
