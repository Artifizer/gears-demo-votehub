//! What runs next to the API: the outbox, the consumer and the engine's own work.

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
        let consumer = tokio::select! {
            () = cancel.cancelled() => None,
            started = self.start_consumer() => Some(started?),
        };
        if let Some(consumer) = consumer {
            ready.notify();
            tokio::join!(
                vh_gear_support::consumer::keep(consumer, self.sweep_interval, &cancel, || {
                    self.start_consumer()
                }),
                self.keep_publishing(&self.consumption.changed, &cancel),
                self.keep_working(&cancel),
            );
        }
        outbox.stop().await;
        Ok(())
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
