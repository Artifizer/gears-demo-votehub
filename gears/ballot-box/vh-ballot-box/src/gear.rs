//! The Ballot Box gear: registration, wiring, REST routes and the event outbox.

use std::sync::{Arc, OnceLock};

use async_trait::async_trait;
use authz_resolver_sdk::PolicyEnforcer;
use axum::Router;
use event_broker_sdk::EventBrokerApi;
use event_broker_sdk::producer::OutboxProducerHandle;
use sea_orm_migration::{MigrationTrait, MigratorTrait};
use tokio_util::sync::CancellationToken;
use toolkit::api::OpenApiRegistry;
use toolkit::client_hub::ClientHub;
use toolkit::lifecycle::ReadySignal;
use toolkit::{DatabaseCapability, Gear, GearCtx, Healthcheck, RestApiCapability};
use toolkit_contract::policy::PolicyStack;
use toolkit_db::{DBProvider, Db, DbError};
use toolkit_security::SecurityContext;
use vh_ballot_box_sdk::BallotBoxApi;
use vh_gear_support::admin::Provider;
use vh_gear_support::startup::StartupCheck;

use crate::config::BallotBoxConfig;
use crate::contract::BallotBoxLocalClient;
use crate::domain::BallotService;
use crate::gts::{ADMIN_BALLOT_COUNTER, NAMESPACE};
use crate::infra::elections::HubElections;
use crate::infra::events::BrokerSink;
use crate::infra::methods::HubMethods;
use crate::infra::storage::migrations::Migrator;
use crate::infra::storage::{AdminCounters, BallotSeal, SqlBallotStore};

/// Ballot Box.
///
/// * `gts_publication`: publishes the documents of [`crate::gts`] before any `init`.
/// * `provides`: registers [`BallotBoxApi`] in the `ClientHub` (in process) and serves it over
///   REST (`/cf/ballot-box/v1`).
/// * registers its `AdminResourcesV1` provider for Product Admin (scoped by its
///   provider plugin instance).
/// * `consumes`: the AuthZ Resolver, asked by the PEP of every method; Election Manager,
///   which says who may vote on what.
/// * `lifecycle`: delivers the outbox.
#[toolkit::gear(
    name = "ballot-box",
    deps = [event_broker],
    capabilities = [db, rest, stateful],
    lifecycle(entry = "serve", stop_timeout = "10s", await_ready),
    gts_publication(entities = crate::gts::documents),
)]
#[toolkit::provides(
    contract = vh_ballot_box_sdk::BallotBoxApi,
    local = Self::build_local,
    transports = [local, rest],
)]
#[toolkit::consumes(contract = authz_resolver_sdk::AuthZResolverApi, from = "authz-resolver")]
#[toolkit::consumes(contract = vh_elections_sdk::ElectionsApi, from = "elections")]
#[derive(Default)]
pub struct BallotBox {
    outbox: OnceLock<OutboxWorker>,
}

/// What delivers the events next to the API.
struct OutboxWorker {
    events: Arc<BrokerSink>,
    hub: Arc<ClientHub>,
    db: Db,
    identity: SecurityContext,
}

impl OutboxWorker {
    /// Starts the event outbox, again while Event Broker is still starting.
    async fn start(&self) -> anyhow::Result<OutboxProducerHandle> {
        vh_gear_support::startup::retry("event outbox", || async {
            let broker = self.hub.get::<dyn EventBrokerApi>()?;
            self.events
                .start(broker, self.db.clone(), self.identity.clone())
                .await
        })
        .await
    }
}

impl BallotBox {
    /// The local [`BallotBoxApi`]: the service `init` built, behind the PEP.
    fn build_local(
        ctx: &GearCtx,
        _policies: Arc<PolicyStack>,
    ) -> anyhow::Result<Arc<dyn BallotBoxApi>> {
        let service = ctx.client_hub().get::<BallotService>()?;
        Ok(Arc::new(BallotBoxLocalClient::new(service)))
    }

    /// Delivers events until the shutdown. Without the outbox no ballot can be accepted,
    /// so the server is ready only after it.
    async fn serve(
        self: Arc<Self>,
        cancel: CancellationToken,
        ready: ReadySignal,
    ) -> anyhow::Result<()> {
        let worker = self
            .outbox
            .get()
            .ok_or_else(|| anyhow::anyhow!("ballot-box is not initialized"))?;
        let outbox = tokio::select! {
            () = cancel.cancelled() => return Ok(()),
            started = worker.start() => started?,
        };
        ready.notify();
        cancel.cancelled().await;
        outbox.stop().await;
        Ok(())
    }
}

#[async_trait]
impl Gear for BallotBox {
    async fn init(&self, ctx: &GearCtx) -> anyhow::Result<()> {
        let config: BallotBoxConfig = ctx.config_expanded_or_default()?;
        config.validate()?;
        let hub = ctx.client_hub();
        let db = ctx.db_required()?.db();
        let events = Arc::new(BrokerSink::default());
        let service = BallotService::new(
            PolicyEnforcer::from_hub(Arc::clone(&hub)),
            Arc::new(SqlBallotStore::new(
                Arc::new(DBProvider::<DbError>::new(db.clone())),
                Arc::clone(&events) as _,
                Arc::new(BallotSeal::new(&config.sealing_key)?),
            )),
            Arc::new(HubElections(Arc::clone(&hub))),
            Arc::new(HubMethods(Arc::clone(&hub))),
        );
        hub.register::<BallotService>(Arc::new(service));
        let worker = OutboxWorker {
            events,
            hub,
            db,
            identity: SecurityContext::builder()
                .subject_id(config.service_subject_id)
                .subject_tenant_id(config.root_tenant_id)
                .build()?,
        };
        anyhow::ensure!(
            self.outbox.set(worker).is_ok(),
            "ballot-box initialized twice"
        );
        self.wire_ballot_box_api(ctx).await?;
        let counters = AdminCounters(Arc::new(DBProvider::<DbError>::new(
            ctx.db_required()?.db(),
        )));
        Provider::new("ballot-box", PolicyEnforcer::from_hub(ctx.client_hub()))
            .view(&ADMIN_BALLOT_COUNTER, Arc::new(counters))
            .register(ctx, NAMESPACE);
        tracing::info!("ballot-box initialized");
        Ok(())
    }
}

impl DatabaseCapability for BallotBox {
    fn migrations(&self) -> Vec<Box<dyn MigrationTrait>> {
        Migrator::migrations()
    }
}

impl RestApiCapability for BallotBox {
    /// Every write records an event, so there is no traffic before the outbox runs.
    fn healthcheck(&self, _ctx: &GearCtx) -> Option<Arc<dyn Healthcheck>> {
        let events = Arc::clone(&self.outbox.get()?.events);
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
        let service = ctx.client_hub().get::<dyn BallotBoxApi>()?;
        Ok(crate::api::rest::register_routes(router, openapi, service))
    }
}
