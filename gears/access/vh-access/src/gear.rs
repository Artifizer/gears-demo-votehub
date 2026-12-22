//! The Access gear: registration, wiring and REST routes.

use std::sync::Arc;

use anyhow::Context;
use async_trait::async_trait;
use authz_resolver_sdk::plugin_api::BatchConcurrency;
use authz_resolver_sdk::{AuthZResolverPluginClient, AuthZResolverPluginSpecV1, PolicyEnforcer};
use axum::Router;
use sea_orm_migration::{MigrationTrait, MigratorTrait};
use tenant_resolver_sdk::TenantResolverClient;
use toolkit::api::OpenApiRegistry;
use toolkit::plugins::bind_plugin_instances;
use toolkit::{DatabaseCapability, Gear, GearCtx, RestApiCapability};
use toolkit_contract::policy::PolicyStack;
use toolkit_db::{DBProvider, DbError};
use uuid::Uuid;
use vh_access_sdk::AccessApi;

use crate::config::AccessConfig;
use crate::contract::AccessLocalClient;
use crate::domain::decision::Held;
use crate::domain::plugin::AccessPlugin;
use crate::domain::policy::Grantee;
use crate::domain::ports::{AssignmentStore, Directory};
use crate::domain::{AccessService, DecisionPoint};
use crate::infra::directory::PlatformDirectory;
use crate::infra::storage::SqlAssignmentStore;
use crate::infra::storage::migrations::Migrator;

/// Access.
///
/// * `gts_publication`: publishes the documents of [`crate::gts`] and the plugin
///   instance before any `init`.
/// * binds the decision point as an `AuthZ` Resolver plugin.
/// * `provides`: registers [`AccessApi`] in the `ClientHub` and serves it over REST
///   (`/cf/access/v1`).
#[toolkit::gear(
    name = "access",
    deps = [tenant_resolver],
    capabilities = [db, rest],
    gts_publication(entities = crate::gts::documents),
)]
#[toolkit::provides(
    contract = vh_access_sdk::AccessApi,
    local = Self::build_local,
    transports = [local, rest],
)]
#[toolkit::consumes(contract = authz_resolver_sdk::AuthZResolverApi, from = "authz-resolver")]
#[derive(Default)]
pub struct Access;

struct Parts {
    config: AccessConfig,
    store: Arc<dyn AssignmentStore>,
    directory: Arc<dyn Directory>,
    decisions: Arc<DecisionPoint>,
}

impl Access {
    fn parts(ctx: &GearCtx) -> anyhow::Result<Parts> {
        let config: AccessConfig = ctx.config_or_default()?;
        let db = Arc::new(DBProvider::<DbError>::new(ctx.db_required()?.db()));
        let store: Arc<dyn AssignmentStore> = Arc::new(SqlAssignmentStore::new(db));
        let tenants = ctx.client_hub().get::<dyn TenantResolverClient>()?;
        let directory: Arc<dyn Directory> =
            Arc::new(PlatformDirectory::new(tenants, ctx.client_hub()));
        let bootstrap = bootstrap(&config)?;
        let decisions = Arc::new(DecisionPoint::new(
            Arc::clone(&store),
            Arc::clone(&directory),
            bootstrap,
        ));
        Ok(Parts {
            config,
            store,
            directory,
            decisions,
        })
    }

    /// The local [`AccessApi`]: the domain service behind the PEP.
    fn build_local(
        ctx: &GearCtx,
        _policies: Arc<PolicyStack>,
    ) -> anyhow::Result<Arc<dyn AccessApi>> {
        let parts = Self::parts(ctx)?;
        let enforcer = PolicyEnforcer::from_hub(ctx.client_hub());
        Ok(Arc::new(AccessLocalClient::new(Arc::new(
            AccessService::new(enforcer, parts.decisions, parts.store, parts.directory),
        ))))
    }
}

fn bootstrap(config: &AccessConfig) -> anyhow::Result<Vec<(Uuid, Held)>> {
    config
        .bootstrap_assignments
        .iter()
        .map(|assignment| {
            let grantee = Grantee::parse(&assignment.role).with_context(|| {
                format!(
                    "access.bootstrap_assignments: unknown role {}",
                    assignment.role
                )
            })?;
            Ok((
                assignment.subject_id,
                Held {
                    grantee,
                    tenant_id: assignment.tenant_id,
                    collection_id: None,
                },
            ))
        })
        .collect()
}

#[async_trait]
impl Gear for Access {
    async fn init(&self, ctx: &GearCtx) -> anyhow::Result<()> {
        let parts = Self::parts(ctx)?;
        let plugin: Arc<dyn AuthZResolverPluginClient> = Arc::new(AccessPlugin::new(
            parts.decisions,
            BatchConcurrency::from_config(&parts.config.batch)?,
        ));
        // The other documents of the manifest are not plugin instances.
        let plugins: Vec<_> = ctx
            .gts_publication_manifest()?
            .documents()
            .iter()
            .filter(|(id, _)| id.as_ref().ends_with(crate::gts::PLUGIN_INSTANCE))
            .cloned()
            .collect();
        bind_plugin_instances::<AuthZResolverPluginSpecV1, _>(
            &ctx.client_hub(),
            &plugins,
            &plugin,
        )?;
        self.wire_access_api(ctx).await?;
        tracing::info!(
            bootstrap_assignments = parts.config.bootstrap_assignments.len(),
            "access initialized"
        );
        Ok(())
    }
}

impl DatabaseCapability for Access {
    fn migrations(&self) -> Vec<Box<dyn MigrationTrait>> {
        Migrator::migrations()
    }
}

impl RestApiCapability for Access {
    fn register_rest(
        &self,
        ctx: &GearCtx,
        router: Router,
        openapi: &dyn OpenApiRegistry,
    ) -> anyhow::Result<Router> {
        let service = ctx.client_hub().get::<dyn AccessApi>()?;
        Ok(crate::api::rest::register_routes(router, openapi, service))
    }
}
