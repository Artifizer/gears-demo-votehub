//! The Licensing gear: registration, wiring and REST routes.

use std::sync::Arc;

use async_trait::async_trait;
use authz_resolver_sdk::PolicyEnforcer;
use axum::Router;
use sea_orm_migration::{MigrationTrait, MigratorTrait};
use tenant_resolver_sdk::TenantResolverClient;
use toolkit::api::OpenApiRegistry;
use toolkit::{DatabaseCapability, Gear, GearCtx, RestApiCapability};
use toolkit_contract::policy::PolicyStack;
use toolkit_db::{DBProvider, DbError};
use vh_licensing_sdk::LicensingApi;

use crate::config::LicensingConfig;
use crate::contract::LicensingLocalClient;
use crate::domain::LicensingService;
use crate::infra::accounts::TenantAccounts;
use crate::infra::storage::migrations::Migrator;
use crate::infra::storage::{SqlPlanStore, SqlUsageStore};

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
    deps = [tenant_resolver],
    capabilities = [db, rest],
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
    fn build_local(
        ctx: &GearCtx,
        _policies: Arc<PolicyStack>,
    ) -> anyhow::Result<Arc<dyn LicensingApi>> {
        let enforcer = PolicyEnforcer::from_hub(ctx.client_hub());
        let config: LicensingConfig = ctx.config_or_default()?;
        config.validate()?;
        let db = Arc::new(DBProvider::<DbError>::new(ctx.db_required()?.db()));
        let tenants = ctx.client_hub().get::<dyn TenantResolverClient>()?;
        Ok(Arc::new(LicensingLocalClient::new(Arc::new(
            LicensingService::new(
                enforcer,
                config.catalog,
                config.default_plan,
                Arc::new(SqlPlanStore::new(Arc::clone(&db))),
                Arc::new(SqlUsageStore::new(db)),
                Arc::new(TenantAccounts(tenants)),
            ),
        ))))
    }
}

#[async_trait]
impl Gear for Licensing {
    async fn init(&self, ctx: &GearCtx) -> anyhow::Result<()> {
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

impl DatabaseCapability for Licensing {
    fn migrations(&self) -> Vec<Box<dyn MigrationTrait>> {
        Migrator::migrations()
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
