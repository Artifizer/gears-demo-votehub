//! The Notification Manager gear: registration, wiring and REST routes and its worker.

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
use vh_notifications_sdk::NotificationsApi;

use crate::config::NotificationsConfig;
use crate::contract::NotificationsLocalClient;
use crate::domain::ports::Mailer;
use crate::domain::sending::Channels;
use crate::domain::{Dispatcher, NotificationService, Sender};
use crate::gts::{ADMIN_DELIVERY, ADMIN_WEBHOOK, NAMESPACE};
use crate::infra::events::Consumption;
use crate::infra::http::HttpOutbound;
use crate::infra::platform::HubPlatform;
use crate::infra::secrets::HubSecrets;
use crate::infra::smtp::SmtpMailer;
use crate::infra::storage::migrations::Migrator;
use crate::infra::storage::{AdminDeliveries, AdminWebhooks, SqlNotificationStore};
use crate::infra::worker::Worker;

/// Notification Manager.
///
/// * `gts_publication`: publishes the documents of [`crate::gts`] before any `init`.
/// * `provides`: registers [`NotificationsApi`] in the `ClientHub` (in process) and serves it over
///   REST (`/cf/notifications/v1`).
/// * registers its `AdminResourcesV1` provider for Product Admin (scoped by its
///   provider plugin instance).
/// * `consumes`: the AuthZ Resolver, asked by the PEP of every method; Election Manager
///   and Results Engine, whose titles and totals go into deliveries and mails.
/// * `lifecycle`: consumes events and sends deliveries and mails.
#[toolkit::gear(
    name = "notifications",
    deps = [event_broker, credstore, tenant_resolver],
    capabilities = [db, rest, stateful],
    lifecycle(entry = "serve", stop_timeout = "10s", await_ready),
    gts_publication(entities = crate::gts::documents),
)]
#[toolkit::provides(
    contract = vh_notifications_sdk::NotificationsApi,
    local = Self::build_local,
    transports = [local, rest],
)]
#[toolkit::consumes(contract = authz_resolver_sdk::AuthZResolverApi, from = "authz-resolver")]
#[toolkit::consumes(contract = vh_elections_sdk::ElectionsApi, from = "elections")]
#[toolkit::consumes(contract = vh_results_sdk::ResultsApi, from = "results")]
#[derive(Default)]
pub struct Notifications {
    worker: OnceLock<Worker>,
}

impl Notifications {
    /// The local [`NotificationsApi`]: the service `init` built, behind the PEP.
    fn build_local(
        ctx: &GearCtx,
        _policies: Arc<PolicyStack>,
    ) -> anyhow::Result<Arc<dyn NotificationsApi>> {
        let service = ctx.client_hub().get::<NotificationService>()?;
        Ok(Arc::new(NotificationsLocalClient::new(service)))
    }

    /// Sends until the shutdown.
    async fn serve(
        self: Arc<Self>,
        cancel: CancellationToken,
        ready: ReadySignal,
    ) -> anyhow::Result<()> {
        let worker = self
            .worker
            .get()
            .ok_or_else(|| anyhow::anyhow!("notifications is not initialized"))?;
        worker.run(cancel, ready).await
    }
}

#[async_trait]
impl Gear for Notifications {
    async fn init(&self, ctx: &GearCtx) -> anyhow::Result<()> {
        let config: NotificationsConfig = ctx.config_or_default()?;
        config.validate()?;
        let hub = ctx.client_hub();
        let db = ctx.db_required()?.db();
        let identity = SecurityContext::builder()
            .subject_id(config.service_subject_id)
            .subject_tenant_id(config.root_tenant_id)
            .build()?;
        let store = SqlNotificationStore::new(Arc::new(DBProvider::<DbError>::new(db.clone())));
        let platform = Arc::new(HubPlatform::new(Arc::clone(&hub), identity.clone()));
        let secrets = Arc::new(HubSecrets {
            hub: Arc::clone(&hub),
            subject_id: config.service_subject_id,
        });
        let has_mail = config.mail.is_some();
        if !has_mail {
            tracing::info!("no mail relay is configured: voters get no mails");
        }
        let sender = Arc::new(Sender::new(
            Arc::new(store.clone()),
            Channels {
                platform: Arc::clone(&platform) as _,
                secrets: Arc::clone(&secrets) as _,
                outbound: Arc::new(HttpOutbound::new(config.trusted_origins.clone())?),
                mailer: config
                    .mail
                    .clone()
                    .map(|mail| Arc::new(SmtpMailer(mail)) as Arc<dyn Mailer>),
            },
            config.retry_delays(),
            config.deliveries_per_minute,
            config.web_url.clone(),
        ));
        hub.register::<NotificationService>(Arc::new(NotificationService::new(
            PolicyEnforcer::from_hub(Arc::clone(&hub)),
            Arc::new(store.clone()),
            secrets,
            Arc::clone(&sender),
            config.trusted_origins.clone(),
        )));
        let dispatcher = Dispatcher::new(
            Arc::new(store.clone()),
            platform,
            has_mail.then(|| config.reminder_lead()),
        );
        let worker = Worker {
            hub,
            consumption: Consumption {
                dispatcher: Arc::new(dispatcher),
                store,
                db,
                identity,
                added: Arc::new(Notify::new()),
            },
            sender,
        };
        anyhow::ensure!(
            self.worker.set(worker).is_ok(),
            "notifications initialized twice"
        );
        self.wire_notifications_api(ctx).await?;
        let hub = ctx.client_hub();
        let db = Arc::new(DBProvider::<DbError>::new(ctx.db_required()?.db()));
        let webhooks = AdminWebhooks {
            db: Arc::clone(&db),
            service: hub.get::<NotificationService>()?,
        };
        Provider::new("notifications", PolicyEnforcer::from_hub(hub))
            .view(&ADMIN_WEBHOOK, Arc::new(webhooks))
            .view(&ADMIN_DELIVERY, Arc::new(AdminDeliveries(db)))
            .register(ctx, NAMESPACE);
        tracing::info!("notifications initialized");
        Ok(())
    }
}

impl DatabaseCapability for Notifications {
    fn migrations(&self) -> Vec<Box<dyn MigrationTrait>> {
        Migrator::migrations()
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
