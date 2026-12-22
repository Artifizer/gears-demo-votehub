//! What runs next to the API: the consumer, the deliveries and the mails.

use std::sync::Arc;
use std::time::Duration;

use chrono::Utc;
use event_broker_sdk::EventBrokerApi;
use tokio::sync::Notify;
use tokio_util::sync::CancellationToken;
use toolkit::client_hub::ClientHub;
use toolkit::lifecycle::ReadySignal;
use toolkit_canonical_errors::CanonicalError;
use vh_gear_support::consumer::{Running, keep};

use super::events::Consumption;
use crate::domain::Sender;

/// How often deliveries and mails that have become due are looked for.
const DUE: Duration = Duration::from_secs(1);
/// How often the consumer is looked after.
const CHECK: Duration = Duration::from_secs(60);
/// The pause after a failure of another gear or the database.
const FAILURE: Duration = Duration::from_secs(10);

/// See the module.
pub struct Worker {
    /// The gear's clients.
    pub hub: Arc<ClientHub>,
    /// Consumes events.
    pub consumption: Consumption,
    /// Sends what is due.
    pub sender: Arc<Sender>,
}

impl Worker {
    async fn start_consumer(&self) -> anyhow::Result<Running> {
        vh_gear_support::startup::retry("event consumer", || async {
            let broker = self.hub.get::<dyn EventBrokerApi>()?;
            self.consumption.start(broker).await
        })
        .await
    }

    /// Runs until `cancel`; ready once events are consumed.
    ///
    /// # Errors
    /// Event Broker does not start.
    pub async fn run(&self, cancel: CancellationToken, ready: ReadySignal) -> anyhow::Result<()> {
        let consumer = tokio::select! {
            () = cancel.cancelled() => return Ok(()),
            started = self.start_consumer() => started?,
        };
        ready.notify();
        let added = &self.consumption.added;
        // A slow endpoint does not hold up the mails.
        tokio::join!(
            keep(consumer, CHECK, &cancel, || self.start_consumer()),
            keep_sending("webhook deliveries", added, &cancel, || {
                self.sender.deliver_due(Utc::now())
            }),
            keep_sending("mails", added, &cancel, || self.sender.mail_due(Utc::now())),
        );
        Ok(())
    }
}

/// Sends until `cancel`, at once again while there may be more. What is being sent at the
/// shutdown is left to the lease: it is sent again after the restart.
async fn keep_sending<F>(
    what: &str,
    added: &Notify,
    cancel: &CancellationToken,
    send: impl Fn() -> F,
) where
    F: Future<Output = Result<bool, CanonicalError>>,
{
    loop {
        let has_more = match cancel.run_until_cancelled(send()).await {
            None => return,
            Some(Ok(has_more)) => has_more,
            Some(Err(err)) => {
                tracing::warn!(error = %err, "sending {what} failed");
                if cancel
                    .run_until_cancelled(tokio::time::sleep(FAILURE))
                    .await
                    .is_none()
                {
                    return;
                }
                false
            }
        };
        if has_more {
            continue;
        }
        tokio::select! {
            () = cancel.cancelled() => return,
            () = added.notified() => {}
            () = tokio::time::sleep(DUE) => {}
        }
    }
}
