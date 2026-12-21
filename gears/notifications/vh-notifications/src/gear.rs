//! The Notification Manager gear: registration, wiring and REST routes.

use std::sync::Arc;

use async_trait::async_trait;
use authz_resolver_sdk::PolicyEnforcer;
use axum::Router;
use toolkit::api::OpenApiRegistry;
use toolkit::{Gear, GearCtx, RestApiCapability};
use toolkit_contract::policy::PolicyStack;
use vh_notifications_sdk::NotificationsApi;

use crate::config::NotificationsConfig;
use crate::contract::NotificationsLocalClient;
use crate::domain::NotificationService;

/// Notification Manager.
///
/// * `gts_publication`: publishes the documents of [`crate::gts`] before any `init`.
/// * `provides`: registers [`NotificationsApi`] in the `ClientHub` (in process) and serves it over
///   REST (`/cf/notifications/v1`).
/// * registers its `AdminResourcesV1` provider for Product Admin (scoped by its
///   provider plugin instance).
/// * `consumes`: the AuthZ Resolver, asked by the PEP of every method.
#[toolkit::gear(
    name = "notifications",
    capabilities = [rest],
    gts_publication(entities = crate::gts::documents),
)]
#[toolkit::provides(
    contract = vh_notifications_sdk::NotificationsApi,
    local = Self::build_local,
    transports = [local, rest],
)]
#[toolkit::consumes(contract = authz_resolver_sdk::AuthZResolverApi, from = "authz-resolver")]
#[derive(Default)]
pub struct Notifications;

impl Notifications {
    /// The local [`NotificationsApi`]: the domain service behind the PEP.
    #[allow(
        clippy::unnecessary_wraps,
        reason = "the signature `#[toolkit::provides]` calls"
    )]
    fn build_local(
        ctx: &GearCtx,
        _policies: Arc<PolicyStack>,
    ) -> anyhow::Result<Arc<dyn NotificationsApi>> {
        let enforcer = PolicyEnforcer::from_hub(ctx.client_hub());
        Ok(Arc::new(NotificationsLocalClient::new(Arc::new(
            NotificationService::new(enforcer),
        ))))
    }
}

#[async_trait]
impl Gear for Notifications {
    async fn init(&self, ctx: &GearCtx) -> anyhow::Result<()> {
        let _config: NotificationsConfig = ctx.config_or_default()?;
        self.wire_notifications_api(ctx).await?;
        vh_gear_support::admin::register_provider(
            ctx,
            "notifications",
            crate::gts::NAMESPACE,
            crate::gts::ADMIN_TYPES,
        );
        tracing::info!("notifications initialized");
        Ok(())
    }
}

impl RestApiCapability for Notifications {
    fn register_rest(
        &self,
        ctx: &GearCtx,
        router: Router,
        openapi: &dyn OpenApiRegistry,
    ) -> anyhow::Result<Router> {
        let service = ctx.client_hub().get::<dyn NotificationsApi>()?;
        Ok(crate::api::rest::register_routes(router, openapi, service))
    }
}
