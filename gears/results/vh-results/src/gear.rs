//! The Results Engine gear: registration, wiring, REST routes and its worker.

use std::sync::{Arc, OnceLock};

use async_trait::async_trait;
use authz_resolver_sdk::PolicyEnforcer;
use axum::Router;
use sea_orm_migration::{MigrationTrait, MigratorTrait};
use tokio::sync::Notify;
use tokio_util::sync::CancellationToken;
use toolkit::api::OpenApiRegistry;
use toolkit::lifecycle::ReadySignal;
use toolkit::{DatabaseCapability, Gear, GearCtx, RestApiCapability};
use toolkit_contract::policy::PolicyStack;
use toolkit_db::{DBProvider, DbError};
use toolkit_security::SecurityContext;
use vh_gear_support::admin::Provider;
use vh_results_sdk::ResultsApi;

use crate::config::ResultsConfig;
use crate::contract::ResultsLocalClient;
use crate::domain::engine::Timing;
use crate::domain::{Engine, ResultsService};
use crate::gts::{ADMIN_RESULT, NAMESPACE};
use crate::infra::ballots::HubBallots;
use crate::infra::elections::HubElections;
use crate::infra::events::BrokerSink;
use crate::infra::events::consumer::Consumption;
use crate::infra::methods::HubMethods;
use crate::infra::storage::migrations::Migrator;
use crate::infra::storage::{AdminResults, SqlResultsStore};
use crate::infra::worker::{Switch, Worker};

/// Results Engine.
///
/// * `gts_publication`: publishes the documents of [`crate::gts`] before any `init`.
/// * `provides`: registers [`ResultsApi`] in the `ClientHub` (in process) and serves it over
///   REST (`/cf/results/v1`).
/// * registers its `AdminResourcesV1` provider for Product Admin (scoped by its
///   provider plugin instance).
/// * `consumes`: the AuthZ Resolver, asked by the PEP of every method; Election Manager
///   and Ballot Box, which hold the elections and the ballots.
/// * `lifecycle`: consumes and delivers events and works on closed elections.
#[toolkit::gear(
    name = "results",
    deps = [event_broker],
    capabilities = [db, rest, stateful],
    lifecycle(entry = "serve", stop_timeout = "10s", await_ready),
    gts_publication(entities = crate::gts::documents),
)]
#[toolkit::provides(
    contract = vh_results_sdk::ResultsApi,
    local = Self::build_local,
    transports = [local, rest],
)]
#[toolkit::consumes(contract = authz_resolver_sdk::AuthZResolverApi, from = "authz-resolver")]
#[toolkit::consumes(contract = vh_elections_sdk::ElectionsApi, from = "elections")]
#[toolkit::consumes(contract = vh_ballot_box_sdk::BallotBoxApi, from = "ballot-box")]
#[derive(Default)]
pub struct Results {
    worker: OnceLock<Worker>,
}

impl Results {
    /// The local [`ResultsApi`]: the service `init` built, behind the PEP.
    fn build_local(
        ctx: &GearCtx,
        _policies: Arc<PolicyStack>,
    ) -> anyhow::Result<Arc<dyn ResultsApi>> {
        let service = ctx.client_hub().get::<ResultsService>()?;
        Ok(Arc::new(ResultsLocalClient::new(service)))
    }

    /// Counts until the shutdown.
    async fn serve(
        self: Arc<Self>,
        cancel: CancellationToken,
        ready: ReadySignal,
    ) -> anyhow::Result<()> {
        let worker = self
            .worker
            .get()
            .ok_or_else(|| anyhow::anyhow!("results is not initialized"))?;
        worker.run(cancel, ready).await
    }
}

#[async_trait]
impl Gear for Results {
    async fn init(&self, ctx: &GearCtx) -> anyhow::Result<()> {
        let config: ResultsConfig = ctx.config_or_default()?;
        config.validate()?;
        let hub = ctx.client_hub();
        let db = ctx.db_required()?.db();
        let identity = SecurityContext::builder()
            .subject_id(config.service_subject_id)
            .subject_tenant_id(config.root_tenant_id)
            .build()?;
        let events = Arc::new(BrokerSink::default());
        let store = SqlResultsStore::new(
            Arc::new(DBProvider::<DbError>::new(db.clone())),
            Arc::clone(&events) as _,
        );
        let elections = Arc::new(HubElections {
            hub: Arc::clone(&hub),
            identity: identity.clone(),
        });
        let engine = Engine::new(
            Arc::new(store.clone()),
            Arc::clone(&elections) as _,
            Arc::new(HubBallots {
                hub: Arc::clone(&hub),
                identity: identity.clone(),
            }),
            Arc::new(HubMethods(Arc::clone(&hub))),
            Timing::default(),
        );
        hub.register::<ResultsService>(Arc::new(ResultsService::new(
            PolicyEnforcer::from_hub(Arc::clone(&hub)),
            Arc::new(store.clone()),
            elections,
            config.min_secret_ballots,
        )));
        let results = Arc::new(AdminResults {
            db: Arc::new(DBProvider::<DbError>::new(db.clone())),
            store: store.clone(),
        });
        let worker = Worker {
            hub,
            events,
            consumption: Consumption {
                engine: Arc::new(engine),
                store,
                db,
                identity,
                changed: Arc::new(Notify::new()),
            },
            sweep_interval: config.sweep_interval(),
            switch: Switch(config.stop_file),
        };
        anyhow::ensure!(self.worker.set(worker).is_ok(), "results initialized twice");
        self.wire_results_api(ctx).await?;
        Provider::new("results", PolicyEnforcer::from_hub(ctx.client_hub()))
            .view(&ADMIN_RESULT, Arc::clone(&results) as _)
            .figures_from(results)
            .register(ctx, NAMESPACE);
        tracing::info!("results initialized");
        Ok(())
    }
}

impl DatabaseCapability for Results {
    fn migrations(&self) -> Vec<Box<dyn MigrationTrait>> {
        Migrator::migrations()
    }
}

impl RestApiCapability for Results {
    fn register_rest(
        &self,
        ctx: &GearCtx,
        router: Router,
        openapi: &dyn OpenApiRegistry,
    ) -> anyhow::Result<Router> {
        let service = ctx.client_hub().get::<dyn ResultsApi>()?;
        Ok(crate::api::rest::register_routes(router, openapi, service))
    }
}
