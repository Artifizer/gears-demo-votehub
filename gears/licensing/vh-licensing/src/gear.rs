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
use vh_gear_support::admin::Provider;
use vh_licensing_sdk::LicensingApi;

use crate::config::LicensingConfig;
use crate::contract::LicensingLocalClient;
use crate::domain::LicensingService;
use crate::gts::{ADMIN_ACCOUNT_PLAN, NAMESPACE};
use crate::infra::accounts::TenantAccounts;
use crate::infra::storage::migrations::Migrator;
use crate::infra::storage::{AdminPlans, SqlPlanStore, SqlUsageStore};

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
    /// The local [`LicensingApi`]: the service `init` built, behind the PEP.
    fn build_local(
        ctx: &GearCtx,
        _policies: Arc<PolicyStack>,
    ) -> anyhow::Result<Arc<dyn LicensingApi>> {
        let service = ctx.client_hub().get::<LicensingService>()?;
        Ok(Arc::new(LicensingLocalClient::new(service)))
    }
}

#[async_trait]
impl Gear for Licensing {
    async fn init(&self, ctx: &GearCtx) -> anyhow::Result<()> {
        let config: LicensingConfig = ctx.config_or_default()?;
        config.validate()?;
        let hub = ctx.client_hub();
        let enforcer = PolicyEnforcer::from_hub(Arc::clone(&hub));
        let db = Arc::new(DBProvider::<DbError>::new(ctx.db_required()?.db()));
        let tenants = hub.get::<dyn TenantResolverClient>()?;
        let service = Arc::new(LicensingService::new(
            enforcer.clone(),
            config.catalog,
            config.default_plan,
            Arc::new(SqlPlanStore::new(Arc::clone(&db))),
            Arc::new(SqlUsageStore::new(Arc::clone(&db))),
            Arc::new(TenantAccounts(tenants)),
        ));
        hub.register::<LicensingService>(Arc::clone(&service));
        self.wire_licensing_api(ctx).await?;
        let plans = Arc::new(AdminPlans { db, service });
        Provider::new("licensing", enforcer)
            .view(&ADMIN_ACCOUNT_PLAN, Arc::clone(&plans) as _)
            .figures_from(plans)
            .register(ctx, NAMESPACE);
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
