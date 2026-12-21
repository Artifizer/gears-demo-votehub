//! The Licensing gear: registration, wiring and REST routes.

use std::sync::Arc;

use async_trait::async_trait;
use authz_resolver_sdk::PolicyEnforcer;
use axum::Router;
use toolkit::api::OpenApiRegistry;
use toolkit::{Gear, GearCtx, RestApiCapability};
use toolkit_contract::policy::PolicyStack;
use vh_licensing_sdk::LicensingApi;

use crate::config::LicensingConfig;
use crate::contract::LicensingLocalClient;
use crate::domain::LicensingService;

/// Licensing.
///
/// * `gts_publication`: publishes the documents of [`crate::gts`] before any `init`.
/// * `provides`: registers [`LicensingApi`] in the `ClientHub` (in process) and serves it over
///   REST (`/cf/licensing/v1`).
/// * registers its `AdminResourcesV1` provider for Product Admin (scoped by its
///   provider plugin instance).
/// * `consumes`: the AuthZ Resolver, asked by the PEP of every method.
#[toolkit::gear(
    name = "licensing",
    capabilities = [rest],
    gts_publication(entities = crate::gts::documents),
)]
#[toolkit::provides(
    contract = vh_licensing_sdk::LicensingApi,
    local = Self::build_local,
    transports = [local, rest],
)]
#[toolkit::consumes(contract = authz_resolver_sdk::AuthZResolverApi, from = "authz-resolver")]
#[derive(Default)]
pub struct Licensing;

impl Licensing {
    /// The local [`LicensingApi`]: the domain service behind the PEP.
    #[allow(
        clippy::unnecessary_wraps,
        reason = "the signature `#[toolkit::provides]` calls"
    )]
    fn build_local(
        ctx: &GearCtx,
        _policies: Arc<PolicyStack>,
    ) -> anyhow::Result<Arc<dyn LicensingApi>> {
        let enforcer = PolicyEnforcer::from_hub(ctx.client_hub());
        Ok(Arc::new(LicensingLocalClient::new(Arc::new(
            LicensingService::new(enforcer),
        ))))
    }
}

#[async_trait]
impl Gear for Licensing {
    async fn init(&self, ctx: &GearCtx) -> anyhow::Result<()> {
        let _config: LicensingConfig = ctx.config_or_default()?;
        self.wire_licensing_api(ctx).await?;
        vh_gear_support::admin::register_provider(
            ctx,
            "licensing",
            crate::gts::NAMESPACE,
            crate::gts::ADMIN_TYPES,
        );
        tracing::info!("licensing initialized");
        Ok(())
    }
}

impl RestApiCapability for Licensing {
    fn register_rest(
        &self,
        ctx: &GearCtx,
        router: Router,
        openapi: &dyn OpenApiRegistry,
    ) -> anyhow::Result<Router> {
        let service = ctx.client_hub().get::<dyn LicensingApi>()?;
        Ok(crate::api::rest::register_routes(router, openapi, service))
    }
}
