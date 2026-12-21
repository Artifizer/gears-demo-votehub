//! The Notification Manager service.
//!
//! Every method first asks the PDP (docs/arch/authorization.md §4), then, in phase 5,
//! answers `Unimplemented`. Phase 7 adds webhook storage (secrets in the credential
//! store), signed delivery with retries, and e-mail through the outbound API gateway.

use authz_resolver_sdk::{PolicyEnforcer, ResourceType};
use toolkit_canonical_errors::CanonicalError;
use toolkit_macros::domain_model;
use toolkit_security::SecurityContext;
use uuid::Uuid;
use vh_gear_support::pep::{ACCESS_DENIED, RESOURCE_PROPERTIES};
use vh_notifications_sdk::WebhookResourceError;
use vh_notifications_sdk::gts::{DELIVERY_TYPE, MESSAGE_TYPE, WEBHOOK_TYPE, actions};
use vh_notifications_sdk::models::{
    Delivery, DeliveryPage, ListQuery, MessagePage, NewWebhook, Webhook, WebhookPage, WebhookPatch,
};

/// PEP descriptor of a webhook.
pub const WEBHOOK: ResourceType = ResourceType::from_static(WEBHOOK_TYPE, RESOURCE_PROPERTIES);
/// PEP descriptor of a delivery.
pub const DELIVERY: ResourceType = ResourceType::from_static(DELIVERY_TYPE, RESOURCE_PROPERTIES);
/// PEP descriptor of a message.
pub const MESSAGE: ResourceType = ResourceType::from_static(MESSAGE_TYPE, RESOURCE_PROPERTIES);

/// Notification Manager operations behind [`vh_notifications_sdk::NotificationsApi`].
#[domain_model]
pub struct NotificationService {
    enforcer: PolicyEnforcer,
}

impl NotificationService {
    /// A service that asks `enforcer` before every operation.
    #[must_use]
    pub fn new(enforcer: PolicyEnforcer) -> Self {
        Self { enforcer }
    }

    /// Authorizes, then answers that the operation is not implemented yet.
    async fn stub<T>(
        &self,
        ctx: &SecurityContext,
        resource: &ResourceType,
        action: &str,
        id: Option<Uuid>,
    ) -> Result<T, CanonicalError> {
        vh_gear_support::authorize(&self.enforcer, ctx, resource, action, id, || {
            WebhookResourceError::permission_denied()
                .with_reason(ACCESS_DENIED)
                .create()
        })
        .await?;
        Err(WebhookResourceError::unimplemented(format!(
            "{action} on {} is implemented in phase 7",
            resource.name()
        ))
        .create())
    }

    /// See [`vh_notifications_sdk::NotificationsApi::list_webhooks`].
    ///
    /// # Errors
    /// `PermissionDenied`; `Unimplemented` until phase 7.
    pub async fn list_webhooks(
        &self,
        ctx: &SecurityContext,
        _query: ListQuery,
    ) -> Result<WebhookPage, CanonicalError> {
        self.stub(ctx, &WEBHOOK, actions::LIST, None).await
    }

    /// See [`vh_notifications_sdk::NotificationsApi::create_webhook`].
    ///
    /// # Errors
    /// `PermissionDenied`; `Unimplemented` until phase 7.
    pub async fn create_webhook(
        &self,
        ctx: &SecurityContext,
        _webhook: NewWebhook,
    ) -> Result<Webhook, CanonicalError> {
        self.stub(ctx, &WEBHOOK, actions::CONFIGURE, None).await
    }

    /// See [`vh_notifications_sdk::NotificationsApi::get_webhook`].
    ///
    /// # Errors
    /// `PermissionDenied`; `Unimplemented` until phase 7.
    pub async fn get_webhook(
        &self,
        ctx: &SecurityContext,
        id: Uuid,
    ) -> Result<Webhook, CanonicalError> {
        self.stub(ctx, &WEBHOOK, actions::GET, Some(id)).await
    }

    /// See [`vh_notifications_sdk::NotificationsApi::update_webhook`].
    ///
    /// # Errors
    /// `PermissionDenied`; `Unimplemented` until phase 7.
    pub async fn update_webhook(
        &self,
        ctx: &SecurityContext,
        id: Uuid,
        _patch: WebhookPatch,
    ) -> Result<Webhook, CanonicalError> {
        self.stub(ctx, &WEBHOOK, actions::CONFIGURE, Some(id)).await
    }

    /// See [`vh_notifications_sdk::NotificationsApi::delete_webhook`].
    ///
    /// # Errors
    /// `PermissionDenied`; `Unimplemented` until phase 7.
    pub async fn delete_webhook(
        &self,
        ctx: &SecurityContext,
        id: Uuid,
    ) -> Result<(), CanonicalError> {
        self.stub(ctx, &WEBHOOK, actions::CONFIGURE, Some(id)).await
    }

    /// See [`vh_notifications_sdk::NotificationsApi::test_webhook`].
    ///
    /// # Errors
    /// `PermissionDenied`; `Unimplemented` until phase 7.
    pub async fn test_webhook(
        &self,
        ctx: &SecurityContext,
        id: Uuid,
    ) -> Result<Delivery, CanonicalError> {
        self.stub(ctx, &WEBHOOK, actions::CONFIGURE, Some(id)).await
    }

    /// See [`vh_notifications_sdk::NotificationsApi::list_deliveries`].
    ///
    /// # Errors
    /// `PermissionDenied`; `Unimplemented` until phase 7.
    pub async fn deliveries(
        &self,
        ctx: &SecurityContext,
        _query: ListQuery,
    ) -> Result<DeliveryPage, CanonicalError> {
        self.stub(ctx, &DELIVERY, actions::LIST, None).await
    }

    /// See [`vh_notifications_sdk::NotificationsApi::list_messages`].
    ///
    /// # Errors
    /// `PermissionDenied`; `Unimplemented` until phase 7.
    pub async fn messages(
        &self,
        ctx: &SecurityContext,
        _query: ListQuery,
    ) -> Result<MessagePage, CanonicalError> {
        self.stub(ctx, &MESSAGE, actions::LIST, None).await
    }
}

#[cfg(test)]
#[path = "service_tests.rs"]
mod service_tests;
