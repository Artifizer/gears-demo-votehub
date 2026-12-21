//! The in-process implementation of [`NotificationsApi`].

use std::sync::Arc;

use async_trait::async_trait;
use toolkit_canonical_errors::CanonicalError;
use toolkit_security::SecurityContext;
use uuid::Uuid;
use vh_notifications_sdk::NotificationsApi;
use vh_notifications_sdk::models::{
    Delivery, DeliveryPage, ListQuery, MessagePage, NewWebhook, Webhook, WebhookPage, WebhookPatch,
};

use crate::domain::NotificationService;

/// [`NotificationsApi`] over the domain service, with no serialization.
pub struct NotificationsLocalClient {
    service: Arc<NotificationService>,
}

impl NotificationsLocalClient {
    /// A client of `service`.
    #[must_use]
    pub fn new(service: Arc<NotificationService>) -> Self {
        Self { service }
    }
}

#[async_trait]
impl NotificationsApi for NotificationsLocalClient {
    async fn list_webhooks(
        &self,
        ctx: SecurityContext,
        query: ListQuery,
    ) -> Result<WebhookPage, CanonicalError> {
        self.service.list_webhooks(&ctx, query).await
    }

    async fn create_webhook(
        &self,
        ctx: SecurityContext,
        webhook: NewWebhook,
    ) -> Result<Webhook, CanonicalError> {
        self.service.create_webhook(&ctx, webhook).await
    }

    async fn get_webhook(&self, ctx: SecurityContext, id: Uuid) -> Result<Webhook, CanonicalError> {
        self.service.get_webhook(&ctx, id).await
    }

    async fn update_webhook(
        &self,
        ctx: SecurityContext,
        id: Uuid,
        patch: WebhookPatch,
    ) -> Result<Webhook, CanonicalError> {
        self.service.update_webhook(&ctx, id, patch).await
    }

    async fn delete_webhook(&self, ctx: SecurityContext, id: Uuid) -> Result<(), CanonicalError> {
        self.service.delete_webhook(&ctx, id).await
    }

    async fn test_webhook(
        &self,
        ctx: SecurityContext,
        id: Uuid,
    ) -> Result<Delivery, CanonicalError> {
        self.service.test_webhook(&ctx, id).await
    }

    async fn list_deliveries(
        &self,
        ctx: SecurityContext,
        query: ListQuery,
    ) -> Result<DeliveryPage, CanonicalError> {
        self.service.deliveries(&ctx, query).await
    }

    async fn list_messages(
        &self,
        ctx: SecurityContext,
        query: ListQuery,
    ) -> Result<MessagePage, CanonicalError> {
        self.service.messages(&ctx, query).await
    }
}
