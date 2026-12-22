//! The Product Admin gear: registration, wiring and REST routes.

use std::sync::{Arc, OnceLock};
use std::time::Duration;

use async_trait::async_trait;
use authz_resolver_sdk::PolicyEnforcer;
use axum::Router;
use sea_orm_migration::{MigrationTrait, MigratorTrait};
use tokio_util::sync::CancellationToken;
use toolkit::api::OpenApiRegistry;
use toolkit::lifecycle::ReadySignal;
use toolkit::{DatabaseCapability, Gear, GearCtx, RestApiCapability};
use toolkit_contract::policy::PolicyStack;
use toolkit_db::{DBProvider, DbError};
use toolkit_security::SecurityContext;
use vh_gear_support::admin::Provider;
use vh_product_admin_sdk::ProductAdminApi;

use crate::config::ProductAdminConfig;
use crate::contract::ProductAdminLocalClient;
use crate::domain::ProductAdminService;
use crate::domain::service::Around;
use crate::gts::{ADMIN_AUDIT_RECORD, NAMESPACE};
use crate::infra::directory::HubDirectory;
use crate::infra::providers::HubProviders;
use crate::infra::storage::migrations::Migrator;
use crate::infra::storage::{AdminAudit, SqlAuditStore};
use crate::infra::worker;

/// Product Admin.
///
/// * `gts_publication`: publishes the documents of [`crate::gts`] before any `init`.
/// * `provides`: registers [`ProductAdminApi`] in the `ClientHub` (in process) and serves it over
///   REST (`/cf/product-admin/v1`).
/// * registers its `AdminResourcesV1` provider next to those of the other gears (scoped by
///   its provider plugin instance).
/// * `consumes`: the AuthZ Resolver, asked by the PEP of every method, and Types Registry,
///   which lists the providers. The providers of the
///   gears and Account Management are looked up in the `ClientHub` at each call.
/// * `lifecycle`: finishes changes that were interrupted.
#[toolkit::gear(
    name = "product-admin",
    capabilities = [db, rest, stateful],
    lifecycle(entry = "serve", stop_timeout = "5s", await_ready),
    gts_publication(entities = crate::gts::documents),
)]
#[toolkit::provides(
    contract = vh_product_admin_sdk::ProductAdminApi,
    local = Self::build_local,
    transports = [local, rest],
)]
#[toolkit::consumes(contract = authz_resolver_sdk::AuthZResolverApi, from = "authz-resolver")]
#[toolkit::consumes(contract = types_registry_sdk::PlatformTypesRegistryApi, from = "types-registry")]
#[derive(Default)]
pub struct ProductAdmin {
    worker: OnceLock<(Arc<ProductAdminService>, Duration)>,
}

impl ProductAdmin {
    /// The local [`ProductAdminApi`]: the service `init` built, behind the PEP.
    fn build_local(
        ctx: &GearCtx,
        _policies: Arc<PolicyStack>,
    ) -> anyhow::Result<Arc<dyn ProductAdminApi>> {
        let service = ctx.client_hub().get::<ProductAdminService>()?;
        Ok(Arc::new(ProductAdminLocalClient::new(service)))
    }

    /// Finishes interrupted changes until the shutdown.
    async fn serve(
        self: Arc<Self>,
        cancel: CancellationToken,
        ready: ReadySignal,
    ) -> anyhow::Result<()> {
        let (service, interval) = self
            .worker
            .get()
            .ok_or_else(|| anyhow::anyhow!("product-admin is not initialized"))?;
        ready.notify();
        worker::reconcile(Arc::clone(service), *interval, cancel).await;
        Ok(())
    }
}

#[async_trait]
impl Gear for ProductAdmin {
    async fn init(&self, ctx: &GearCtx) -> anyhow::Result<()> {
        let config: ProductAdminConfig = ctx.config_or_default()?;
        config.validate()?;
        let hub = ctx.client_hub();
        let enforcer = PolicyEnforcer::from_hub(Arc::clone(&hub));
        let audit = SqlAuditStore(Arc::new(DBProvider::<DbError>::new(
            ctx.db_required()?.db(),
        )));
        let identity = SecurityContext::builder()
            .subject_id(config.service_subject_id)
            .subject_tenant_id(config.root_tenant_id)
            .build()?;
        let around = Around {
            providers: Arc::new(HubProviders(Arc::clone(&hub))),
            directory: Arc::new(HubDirectory(Arc::clone(&hub))),
            audit: Arc::new(audit.clone()),
        };
        let service = Arc::new(ProductAdminService::new(enforcer.clone(), around, identity));
        hub.register::<ProductAdminService>(Arc::clone(&service));
        let worker = (service, config.audit_reconcile_interval());
        anyhow::ensure!(
            self.worker.set(worker).is_ok(),
            "product-admin initialized twice"
        );
        self.wire_product_admin_api(ctx).await?;
        Provider::new("product-admin", enforcer)
            .view(&ADMIN_AUDIT_RECORD, Arc::new(AdminAudit(audit)))
            .register(ctx, NAMESPACE);
        tracing::info!("product-admin initialized");
        Ok(())
    }
}

impl DatabaseCapability for ProductAdmin {
    fn migrations(&self) -> Vec<Box<dyn MigrationTrait>> {
        Migrator::migrations()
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
