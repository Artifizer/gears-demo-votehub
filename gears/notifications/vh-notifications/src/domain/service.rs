//! The Notification Manager service: webhooks, their deliveries and the messages sent.
//!
//! Every method first asks the PDP (docs/arch/authorization.md §4) and works within the
//! scope of its answer.

use std::sync::Arc;

use authz_resolver_sdk::{PolicyEnforcer, ResourceType};
use chrono::Utc;
use serde_json::json;
use toolkit_canonical_errors::CanonicalError;
use toolkit_macros::domain_model;
use toolkit_security::{AccessScope, SecurityContext};
use uuid::Uuid;
use vh_gear_support::pep::{ACCESS_DENIED, RESOURCE_PROPERTIES, authorize, authorize_in_tenant};
use vh_notifications_sdk::gts::{DELIVERY_TYPE, MESSAGE_TYPE, WEBHOOK_TYPE, actions};
use vh_notifications_sdk::models::{
    Delivery, DeliveryPage, ListQuery, MessagePage, NewWebhook, Webhook, WebhookPage, WebhookPatch,
};
use vh_notifications_sdk::{DeliveryResourceError, MessageResourceError, WebhookResourceError};

use super::dispatch::delivery;
use super::ports::{NotificationStore, Outgoing, Secrets, Stored};
use super::{Sender, rules};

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
    store: Arc<dyn NotificationStore>,
    secrets: Arc<dyn Secrets>,
    sender: Arc<Sender>,
    trusted_origins: Vec<String>,
}

fn webhook_denied() -> CanonicalError {
    WebhookResourceError::permission_denied()
        .with_reason(ACCESS_DENIED)
        .create()
}

fn no_webhook(id: Uuid) -> CanonicalError {
    WebhookResourceError::not_found("no such webhook")
        .with_resource(id.to_string())
        .create()
}

impl NotificationService {
    /// A service that asks `enforcer` before every operation; webhooks may use
    /// `trusted_origins` although they are not public.
    #[must_use]
    pub fn new(
        enforcer: PolicyEnforcer,
        store: Arc<dyn NotificationStore>,
        secrets: Arc<dyn Secrets>,
        sender: Arc<Sender>,
        trusted_origins: Vec<String>,
    ) -> Self {
        Self {
            enforcer,
            store,
            secrets,
            sender,
            trusted_origins,
        }
    }

    /// See [`vh_notifications_sdk::NotificationsApi::list_webhooks`].
    ///
    /// # Errors
    /// `InvalidArgument` (the query); `PermissionDenied`.
    pub async fn list_webhooks(
        &self,
        ctx: &SecurityContext,
        query: ListQuery,
    ) -> Result<WebhookPage, CanonicalError> {
        let list = actions::LIST;
        let scope = authorize(&self.enforcer, ctx, &WEBHOOK, list, None, webhook_denied).await?;
        Ok(self.store.webhooks(&scope, &query).await?)
    }

    /// See [`vh_notifications_sdk::NotificationsApi::create_webhook`].
    ///
    /// # Errors
    /// `InvalidArgument`; `PermissionDenied`; `ServiceUnavailable` without `CredStore`.
    pub async fn create_webhook(
        &self,
        ctx: &SecurityContext,
        new: NewWebhook,
    ) -> Result<Webhook, CanonicalError> {
        let tenant_id = new.owner_tenant_id.unwrap_or(ctx.subject_tenant_id());
        let scope = authorize_in_tenant(
            &self.enforcer,
            ctx,
            &WEBHOOK,
            actions::CONFIGURE,
            tenant_id,
            webhook_denied,
        )
        .await?;
        let id = Uuid::new_v4();
        let webhook = Webhook {
            id,
            owner_tenant_id: tenant_id,
            name: new.name.trim().to_owned(),
            url: new.url,
            event_types: new.event_types,
            enabled: true,
            credential_ref: Some(format!("votehub-webhook-{id}")),
            created_at: Utc::now(),
        };
        rules::check(&webhook, &self.trusted_origins)?;
        rules::check_secret(&new.secret)?;
        self.secrets.put(&webhook, new.secret).await?;
        if let Err(err) = self.store.insert_webhook(&scope, &webhook).await {
            self.forget_secret(&webhook).await;
            return Err(err.into());
        }
        Ok(webhook)
    }

    /// See [`vh_notifications_sdk::NotificationsApi::get_webhook`].
    ///
    /// # Errors
    /// `NotFound`; `PermissionDenied`.
    pub async fn get_webhook(
        &self,
        ctx: &SecurityContext,
        id: Uuid,
    ) -> Result<Webhook, CanonicalError> {
        let (_, stored) = self.webhook(ctx, actions::GET, id).await?;
        Ok(stored.webhook)
    }

    /// See [`vh_notifications_sdk::NotificationsApi::update_webhook`].
    ///
    /// # Errors
    /// `NotFound`; `InvalidArgument`; `PermissionDenied`; `Aborted` when it changed
    /// meanwhile.
    pub async fn update_webhook(
        &self,
        ctx: &SecurityContext,
        id: Uuid,
        patch: WebhookPatch,
    ) -> Result<Webhook, CanonicalError> {
        let (scope, stored) = self.webhook(ctx, actions::CONFIGURE, id).await?;
        let mut webhook = stored.webhook.clone();
        if let Some(name) = patch.name {
            name.trim().clone_into(&mut webhook.name);
        }
        if let Some(url) = patch.url {
            webhook.url = url;
        }
        if let Some(event_types) = patch.event_types {
            webhook.event_types = event_types;
        }
        if let Some(enabled) = patch.enabled {
            webhook.enabled = enabled;
        }
        rules::check(&webhook, &self.trusted_origins)?;
        if let Some(secret) = &patch.secret {
            rules::check_secret(secret)?;
        }
        if webhook != stored.webhook {
            self.replace(&scope, &webhook, stored.revision, None)
                .await?;
        }
        if let Some(secret) = patch.secret {
            self.secrets.put(&webhook, secret).await?;
        }
        Ok(webhook)
    }

    /// Switches a webhook on or off for a product administrator, whom the caller has
    /// authorized in `scope`: against `revision`, remembered by `key`.
    ///
    /// # Errors
    /// `NotFound`, `InvalidArgument`, `Aborted` after a concurrent change, `Internal`.
    pub async fn enable_as_product_admin(
        &self,
        scope: &AccessScope,
        id: Uuid,
        is_enabled: bool,
        revision: i64,
        key: Uuid,
    ) -> Result<(), CanonicalError> {
        let stored = self.store.webhook(scope, id).await?;
        let mut webhook = stored.ok_or_else(|| no_webhook(id))?.webhook;
        webhook.enabled = is_enabled;
        rules::check(&webhook, &self.trusted_origins)?;
        self.replace(scope, &webhook, revision, Some(key)).await
    }

    async fn replace(
        &self,
        scope: &AccessScope,
        webhook: &Webhook,
        revision: i64,
        admin_edit: Option<Uuid>,
    ) -> Result<(), CanonicalError> {
        let is_kept = self
            .store
            .update_webhook(scope, webhook, revision, admin_edit)
            .await?;
        if is_kept {
            return Ok(());
        }
        Err(
            WebhookResourceError::aborted("the webhook changed meanwhile, try again")
                .with_reason("STALE_VERSION")
                .create(),
        )
    }

    /// See [`vh_notifications_sdk::NotificationsApi::delete_webhook`].
    ///
    /// # Errors
    /// `NotFound`; `PermissionDenied`.
    pub async fn delete_webhook(
        &self,
        ctx: &SecurityContext,
        id: Uuid,
    ) -> Result<(), CanonicalError> {
        let (scope, stored) = self.webhook(ctx, actions::CONFIGURE, id).await?;
        self.store.delete_webhook(&scope, id).await?;
        self.forget_secret(&stored.webhook).await;
        Ok(())
    }

    /// See [`vh_notifications_sdk::NotificationsApi::test_webhook`].
    ///
    /// # Errors
    /// `NotFound`; `PermissionDenied`; `ResourceExhausted` above the tenant's limit.
    pub async fn test_webhook(
        &self,
        ctx: &SecurityContext,
        id: Uuid,
    ) -> Result<Delivery, CanonicalError> {
        let (_, stored) = self.webhook(ctx, actions::CONFIGURE, id).await?;
        let webhook = stored.webhook;
        let now = Utc::now();
        let event_id = Uuid::new_v4();
        let event_type = webhook.event_types.first().cloned().unwrap_or_default();
        let body = json!({
            "id": event_id,
            "type": event_type,
            "occurred_at": now,
            "tenant_id": webhook.owner_tenant_id,
            "test": true,
            "data": {"title": "A test of this webhook"},
        });
        let mut delivery = delivery(&webhook, &event_type, event_id, now);
        delivery.test = true;
        let outgoing = Outgoing {
            delivery,
            body: body.to_string(),
        };
        self.sender
            .deliver_now(outgoing, now)
            .await?
            .map_err(|wait| {
                WebhookResourceError::resource_exhausted(format!(
                    "too many webhook requests, try again in {} s",
                    wait.as_secs() + 1
                ))
                .with_quota_violation(
                    "webhook requests per minute",
                    "the tenant's limit is used up",
                )
                .create()
            })
    }

    /// See [`vh_notifications_sdk::NotificationsApi::list_deliveries`].
    ///
    /// # Errors
    /// `InvalidArgument` (the query); `PermissionDenied`.
    pub async fn deliveries(
        &self,
        ctx: &SecurityContext,
        query: ListQuery,
    ) -> Result<DeliveryPage, CanonicalError> {
        let denied = || {
            DeliveryResourceError::permission_denied()
                .with_reason(ACCESS_DENIED)
                .create()
        };
        let list = actions::LIST;
        let scope = authorize(&self.enforcer, ctx, &DELIVERY, list, None, denied).await?;
        Ok(self.store.deliveries(&scope, &query).await?)
    }

    /// See [`vh_notifications_sdk::NotificationsApi::list_messages`].
    ///
    /// # Errors
    /// `InvalidArgument` (the query); `PermissionDenied`.
    pub async fn messages(
        &self,
        ctx: &SecurityContext,
        query: ListQuery,
    ) -> Result<MessagePage, CanonicalError> {
        let denied = || {
            MessageResourceError::permission_denied()
                .with_reason(ACCESS_DENIED)
                .create()
        };
        let list = actions::LIST;
        let scope = authorize(&self.enforcer, ctx, &MESSAGE, list, None, denied).await?;
        Ok(self.store.messages(&scope, &query).await?)
    }

    /// The webhook, and the scope the caller may act on it in.
    async fn webhook(
        &self,
        ctx: &SecurityContext,
        action: &str,
        id: Uuid,
    ) -> Result<(AccessScope, Stored), CanonicalError> {
        let id_of = Some(id);
        let scope = authorize(&self.enforcer, ctx, &WEBHOOK, action, id_of, webhook_denied).await?;
        let stored = self.store.webhook(&scope, id).await?;
        stored
            .map(|stored| (scope, stored))
            .ok_or_else(|| no_webhook(id))
    }

    /// A secret without a webhook does no harm: the caller's request stands without it.
    async fn forget_secret(&self, webhook: &Webhook) {
        if let Err(err) = self.secrets.delete(webhook).await {
            tracing::warn!(webhook_id = %webhook.id, error = %err, "a webhook secret stays behind");
        }
    }
}

#[cfg(test)]
#[path = "service_tests.rs"]
mod service_tests;
