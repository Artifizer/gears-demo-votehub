//! The Product Admin gear: registration, wiring and REST routes.

use std::sync::Arc;

use async_trait::async_trait;
use authz_resolver_sdk::PolicyEnforcer;
use axum::Router;
use toolkit::api::OpenApiRegistry;
use toolkit::{Gear, GearCtx, RestApiCapability};
use toolkit_contract::policy::PolicyStack;
use vh_product_admin_sdk::ProductAdminApi;

use crate::config::ProductAdminConfig;
use crate::contract::ProductAdminLocalClient;
use crate::domain::ProductAdminService;

/// Product Admin.
///
/// * `gts_publication`: publishes the documents of [`crate::gts`] before any `init`.
/// * `provides`: registers [`ProductAdminApi`] in the `ClientHub` (in process) and serves it over
///   REST (`/cf/product-admin/v1`).
/// * registers its `AdminResourcesV1` provider for Product Admin (scoped by its
///   provider plugin instance).
/// * `consumes`: the AuthZ Resolver, asked by the PEP of every method.
#[toolkit::gear(
    name = "product-admin",
    capabilities = [rest],
    gts_publication(entities = crate::gts::documents),
)]
#[toolkit::provides(
    contract = vh_product_admin_sdk::ProductAdminApi,
    local = Self::build_local,
    transports = [local, rest],
)]
#[toolkit::consumes(contract = authz_resolver_sdk::AuthZResolverApi, from = "authz-resolver")]
#[derive(Default)]
pub struct ProductAdmin;

impl ProductAdmin {
    /// The local [`ProductAdminApi`]: the domain service behind the PEP.
    #[allow(
        clippy::unnecessary_wraps,
        reason = "the signature `#[toolkit::provides]` calls"
    )]
    fn build_local(
        ctx: &GearCtx,
        _policies: Arc<PolicyStack>,
    ) -> anyhow::Result<Arc<dyn ProductAdminApi>> {
        let enforcer = PolicyEnforcer::from_hub(ctx.client_hub());
        Ok(Arc::new(ProductAdminLocalClient::new(Arc::new(
            ProductAdminService::new(enforcer),
        ))))
    }
}

#[async_trait]
impl Gear for ProductAdmin {
    async fn init(&self, ctx: &GearCtx) -> anyhow::Result<()> {
        let _config: ProductAdminConfig = ctx.config_or_default()?;
        self.wire_product_admin_api(ctx).await?;
        vh_gear_support::admin::register_provider(
            ctx,
            "product-admin",
            crate::gts::NAMESPACE,
            crate::gts::ADMIN_TYPES,
        );
        tracing::info!("product-admin initialized");
        Ok(())
    }
}

impl RestApiCapability for ProductAdmin {
    fn register_rest(
        &self,
        ctx: &GearCtx,
        router: Router,
        openapi: &dyn OpenApiRegistry,
    ) -> anyhow::Result<Router> {
        let service = ctx.client_hub().get::<dyn ProductAdminApi>()?;
        Ok(crate::api::rest::register_routes(router, openapi, service))
    }
}
