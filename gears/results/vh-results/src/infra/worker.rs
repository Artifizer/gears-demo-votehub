//! What runs next to the API: the outbox, the consumer and the engine's own work.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use chrono::Utc;
use event_broker_sdk::EventBrokerApi;
use event_broker_sdk::producer::OutboxProducerHandle;
use tokio::sync::Notify;
use tokio::time::MissedTickBehavior;
use tokio_util::sync::CancellationToken;
use toolkit::client_hub::ClientHub;
use toolkit::lifecycle::ReadySignal;
use toolkit_canonical_errors::CanonicalError;
use vh_gear_support::consumer::Running;

use super::events::BrokerSink;
use super::events::consumer::Consumption;
use crate::domain::Engine;

/// Live figures of an election are published at most four times a second (DESIGN §8.2).
const PUBLISH_PAUSE: Duration = Duration::from_millis(250);
/// How often closed and released elections are looked for.
const DUE: Duration = Duration::from_secs(1);
/// How often the switch is looked at.
const SWITCH: Duration = Duration::from_millis(250);

/// See the module.
pub struct Worker {
    /// The gear's clients.
    pub hub: Arc<ClientHub>,
    /// Publishes events.
    pub events: Arc<BrokerSink>,
    /// Consumes events.
    pub consumption: Consumption,
    /// See `ResultsConfig::sweep_interval_secs`.
    pub sweep_interval: Duration,
    /// Stops the counting for the recovery demo.
    pub switch: Switch,
}

/// The engine counts nothing while the file exists (`ResultsConfig::stop_file`).
pub struct Switch(pub Option<PathBuf>);

impl Switch {
    async fn is_off(&self) -> bool {
        match &self.0 {
            Some(file) => tokio::fs::try_exists(file).await.unwrap_or(false),
            None => false,
        }
    }

    /// Returns once the switch is in the wanted position; never without a file to wait for.
    async fn turned(&self, off: bool) {
        if self.0.is_none() && off {
            return std::future::pending().await;
        }
        while self.is_off().await != off {
            tokio::time::sleep(SWITCH).await;
        }
    }
}

impl Worker {
    fn engine(&self) -> &Engine {
        &self.consumption.engine
    }

    async fn start_outbox(&self) -> anyhow::Result<OutboxProducerHandle> {
        vh_gear_support::startup::retry("event outbox", || async {
            let broker = self.hub.get::<dyn EventBrokerApi>()?;
            let identity = self.consumption.identity.clone();
            self.events
                .start(broker, self.consumption.db.clone(), identity)
                .await
        })
        .await
    }

    async fn start_consumer(&self) -> anyhow::Result<Running> {
        vh_gear_support::startup::retry("event consumer", || async {
            let broker = self.hub.get::<dyn EventBrokerApi>()?;
            self.consumption.start(broker).await
        })
        .await
    }

    /// Runs until `cancel`; ready once events are delivered and consumed.
    ///
    /// # Errors
    /// Event Broker does not start.
    pub async fn run(&self, cancel: CancellationToken, ready: ReadySignal) -> anyhow::Result<()> {
        let outbox = tokio::select! {
            () = cancel.cancelled() => return Ok(()),
            started = self.start_outbox() => started?,
        };
        let counted = self.count_while_on(&cancel, ready).await;
        outbox.stop().await;
        counted
    }

    /// Counts whenever the engine is switched on, until `cancel`.
    async fn count_while_on(
        &self,
        cancel: &CancellationToken,
        ready: ReadySignal,
    ) -> anyhow::Result<()> {
        let mut ready = Some(ready);
        if self.switch.is_off().await {
            // The server is ready without the engine: voting goes on.
            ready.take().into_iter().for_each(ReadySignal::notify);
        }
        while cancel
            .run_until_cancelled(self.switch.turned(false))
            .await
            .is_some()
        {
            let Some(consumer) = self.consumer(cancel).await? else {
                break;
            };
            ready.take().into_iter().for_each(ReadySignal::notify);
            tracing::info!("the Results Engine counts");
            self.count(consumer, cancel).await;
        }
        Ok(())
    }

    /// A started consumer; none when the server shuts down meanwhile.
    async fn consumer(&self, cancel: &CancellationToken) -> anyhow::Result<Option<Running>> {
        cancel
            .run_until_cancelled(self.start_consumer())
            .await
            .transpose()
    }

    /// Counts until `cancel` or until the engine is switched off.
    async fn count(&self, consumer: Running, cancel: &CancellationToken) {
        let running = cancel.child_token();
        tokio::join!(
            vh_gear_support::consumer::keep(consumer, self.sweep_interval, &running, || {
                self.start_consumer()
            }),
            self.keep_publishing(&self.consumption.changed, &running),
            self.keep_working(&running),
            async {
                if running
                    .run_until_cancelled(self.switch.turned(true))
                    .await
                    .is_some()
                {
                    tracing::warn!("the Results Engine is switched off");
                    running.cancel();
                }
            },
        );
    }

    async fn keep_publishing(&self, changed: &Notify, cancel: &CancellationToken) {
        loop {
            log("publishing live figures", self.engine().publish().await);
            if is_over(cancel, PUBLISH_PAUSE).await {
                return;
            }
            tokio::select! {
                () = cancel.cancelled() => return,
                () = changed.notified() => {}
                // Figures the engine changed itself, or that another server left.
                () = tokio::time::sleep(DUE) => {}
            }
        }
    }

    async fn keep_working(&self, cancel: &CancellationToken) {
        let mut due = tokio::time::interval(DUE);
        let mut sweep = tokio::time::interval(self.sweep_interval);
        due.set_missed_tick_behavior(MissedTickBehavior::Delay);
        sweep.set_missed_tick_behavior(MissedTickBehavior::Delay);
        loop {
            let done = tokio::select! {
                () = cancel.cancelled() => return,
                _ = due.tick() => self.engine().run_due(Utc::now()).await,
                _ = sweep.tick() => self.engine().sweep(Utc::now()).await,
            };
            log("work on results", done);
        }
    }
}

/// Waits for `pause`; `true` when the server shuts down meanwhile.
async fn is_over(cancel: &CancellationToken, pause: Duration) -> bool {
    cancel
        .run_until_cancelled(tokio::time::sleep(pause))
        .await
        .is_none()
}

fn log(what: &str, done: Result<(), CanonicalError>) {
    if let Err(err) = done {
        tracing::warn!(error = %err, "{what} failed");
    }
}

#[cfg(test)]
#[path = "worker_tests.rs"]
mod worker_tests;
