//! The Election Manager gear: registration, wiring, REST routes and the scheduler.

use std::sync::{Arc, OnceLock};

use async_trait::async_trait;
use authz_resolver_sdk::PolicyEnforcer;
use axum::Router;
use chrono::Utc;
use event_broker_sdk::EventBrokerApi;
use event_broker_sdk::producer::OutboxProducerHandle;
use sea_orm_migration::{MigrationTrait, MigratorTrait};
use tokio::time::MissedTickBehavior;
use tokio_util::sync::CancellationToken;
use toolkit::api::OpenApiRegistry;
use toolkit::client_hub::ClientHub;
use toolkit::lifecycle::ReadySignal;
use toolkit::{DatabaseCapability, Gear, GearCtx, Healthcheck, RestApiCapability};
use toolkit_contract::policy::PolicyStack;
use toolkit_db::{DBProvider, Db, DbError};
use toolkit_security::SecurityContext;
use vh_elections_sdk::ElectionsApi;
use vh_gear_support::admin::Provider;
use vh_gear_support::startup::StartupCheck;

use crate::config::ElectionsConfig;
use crate::contract::ElectionsLocalClient;
use crate::domain::ElectionService;
use crate::gts::{ADMIN_ELECTION, NAMESPACE};
use crate::infra::events::BrokerSink;
use crate::infra::methods::HubMethods;
use crate::infra::platform::HubPlatform;
use crate::infra::results::HubResults;
use crate::infra::storage::migrations::Migrator;
use crate::infra::storage::{AdminElections, SqlElectionStore};

/// Election Manager.
///
/// * `gts_publication`: publishes the documents of [`crate::gts`] before any `init`.
/// * `provides`: registers [`ElectionsApi`] in the `ClientHub` (in process) and serves
///   it over REST (`/cf/elections/v1`).
/// * registers its `AdminResourcesV1` provider for Product Admin (scoped by its
///   provider plugin instance).
/// * `consumes`: the AuthZ Resolver, asked by the PEP of every method; Access and
///   Licensing, which are asked who may vote and what the plan allows; Results Engine,
///   which is asked before a release whether every ballot is counted.
/// * `lifecycle`: delivers the outbox, and opens and closes elections at their times.
#[toolkit::gear(
    name = "elections",
    deps = [event_broker, resource_group, tenant_resolver],
    capabilities = [db, rest, stateful],
    lifecycle(entry = "serve", stop_timeout = "10s", await_ready),
    gts_publication(entities = crate::gts::documents),
)]
#[toolkit::provides(
    contract = vh_elections_sdk::ElectionsApi,
    local = Self::build_local,
    transports = [local, rest],
)]
#[toolkit::consumes(contract = authz_resolver_sdk::AuthZResolverApi, from = "authz-resolver")]
#[toolkit::consumes(contract = vh_access_sdk::AccessApi, from = "access")]
#[toolkit::consumes(contract = vh_licensing_sdk::LicensingApi, from = "licensing")]
#[toolkit::consumes(contract = vh_results_sdk::ResultsApi, from = "results")]
#[derive(Default)]
pub struct Elections {
    worker: OnceLock<Worker>,
}

/// What runs next to the API.
struct Worker {
    service: Arc<ElectionService>,
    events: Arc<BrokerSink>,
    hub: Arc<ClientHub>,
    db: Db,
    identity: SecurityContext,
    config: ElectionsConfig,
}

impl Worker {
    fn new(ctx: &GearCtx) -> anyhow::Result<Self> {
        let events = Arc::new(BrokerSink::default());
        let config: ElectionsConfig = ctx.config_or_default()?;
        config.validate()?;
        let hub = ctx.client_hub();
        let db = ctx.db_required()?.db();
        let identity = SecurityContext::builder()
            .subject_id(config.service_subject_id)
            .subject_tenant_id(config.root_tenant_id)
            .build()?;
        let service = ElectionService::new(
            PolicyEnforcer::from_hub(Arc::clone(&hub)),
            Arc::new(SqlElectionStore::new(
                Arc::new(DBProvider::<DbError>::new(db.clone())),
                Arc::clone(&events) as _,
            )),
            Arc::new(HubPlatform::new(Arc::clone(&hub), identity.clone())),
            Arc::new(HubMethods(Arc::clone(&hub))),
            Arc::new(HubResults(Arc::clone(&hub))),
        );
        Ok(Self {
            service: Arc::new(service),
            events,
            hub,
            db,
            identity,
            config,
        })
    }

    /// Starts the event outbox, again while Event Broker is still starting.
    async fn start_events(&self) -> anyhow::Result<OutboxProducerHandle> {
        vh_gear_support::startup::retry("event outbox", || async {
            let broker = self.hub.get::<dyn EventBrokerApi>()?;
            self.events
                .start(broker, self.db.clone(), self.identity.clone())
                .await
        })
        .await
    }

    async fn run_scheduler(&self) {
        let mut due = tokio::time::interval(self.config.scheduler_interval());
        let mut limits = tokio::time::interval(self.config.limits_interval());
        due.set_missed_tick_behavior(MissedTickBehavior::Delay);
        limits.set_missed_tick_behavior(MissedTickBehavior::Delay);
        loop {
            let round = tokio::select! {
                _ = due.tick() => self.service.run_due(Utc::now()).await,
                _ = limits.tick() => self.service.refresh_limits(Utc::now()).await,
            };
            if let Err(err) = round {
                tracing::warn!(error = %err, "election scheduler round failed");
            }
        }
    }
}

impl Elections {
    /// The local [`ElectionsApi`]: the service `init` built, behind the PEP.
    fn build_local(
        ctx: &GearCtx,
        _policies: Arc<PolicyStack>,
    ) -> anyhow::Result<Arc<dyn ElectionsApi>> {
        let service = ctx.client_hub().get::<ElectionService>()?;
        Ok(Arc::new(ElectionsLocalClient::new(service)))
    }

    /// Starts the event outbox, then opens and closes elections until the shutdown.
    /// Without the outbox no transition can be recorded, so the server is ready only
    /// after it.
    async fn serve(
        self: Arc<Self>,
        cancel: CancellationToken,
        ready: ReadySignal,
    ) -> anyhow::Result<()> {
        let worker = self
            .worker
            .get()
            .ok_or_else(|| anyhow::anyhow!("elections is not initialized"))?;
        let outbox = tokio::select! {
            () = cancel.cancelled() => return Ok(()),
            started = worker.start_events() => started?,
        };
        ready.notify();
        tokio::select! {
            () = cancel.cancelled() => {}
            () = worker.run_scheduler() => {}
        }
        outbox.stop().await;
        Ok(())
    }
}

#[async_trait]
impl Gear for Elections {
    async fn init(&self, ctx: &GearCtx) -> anyhow::Result<()> {
        let worker = Worker::new(ctx)?;
        ctx.client_hub()
            .register::<ElectionService>(Arc::clone(&worker.service));
        anyhow::ensure!(
            self.worker.set(worker).is_ok(),
            "elections initialized twice"
        );
        self.wire_elections_api(ctx).await?;
        let hub = ctx.client_hub();
        let elections = Arc::new(AdminElections {
            db: Arc::new(DBProvider::<DbError>::new(ctx.db_required()?.db())),
            service: hub.get::<ElectionService>()?,
        });
        Provider::new("elections", PolicyEnforcer::from_hub(hub))
            .view(&ADMIN_ELECTION, Arc::clone(&elections) as _)
            .figures_from(elections)
            .register(ctx, NAMESPACE);
        tracing::info!("elections initialized");
        Ok(())
    }
}

impl DatabaseCapability for Elections {
    fn migrations(&self) -> Vec<Box<dyn MigrationTrait>> {
        Migrator::migrations()
    }
}

impl RestApiCapability for Elections {
    /// Every write records an event, so there is no traffic before the outbox runs.
    fn healthcheck(&self, _ctx: &GearCtx) -> Option<Arc<dyn Healthcheck>> {
        let events = Arc::clone(&self.worker.get()?.events);
        Some(Arc::new(StartupCheck::new("event-outbox", move || {
            events.is_started()
        })))
    }

    fn register_rest(
        &self,
        ctx: &GearCtx,
        router: Router,
        openapi: &dyn OpenApiRegistry,
    ) -> anyhow::Result<Router> {
        let service = ctx.client_hub().get::<dyn ElectionsApi>()?;
        Ok(crate::api::rest::register_routes(router, openapi, service))
    }
}
