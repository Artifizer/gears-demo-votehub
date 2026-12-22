//! What the event consumers of VoteHub's gears have in common (feature `consumer`).
//!
//! Event Broker does not serve named consumer groups yet (PG-08), so a gear creates one
//! group without a name, stores its id under the name it would have and joins it again
//! after every restart. The position in the log is stored in the gear's own database, in
//! the transaction of the change an event made.

use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use async_trait::async_trait;
use event_broker_sdk::consumer::{
    ConsumerGroupRef, ConsumerHandle, ConsumerProfile, ConsumerRetry, ConsumerRuntimeEvent,
    ConsumerRuntimeListener, Fallback, LocalDbOffsetManager, SubscriptionInterest, TxEventHandler,
};
use event_broker_sdk::{
    BarrierMode, ConsumerBuilder, ConsumerError, ConsumerGroupId, CreateConsumerGroupRequest,
    EventBrokerApi, EventBrokerError, GtsIdPattern, GtsInstanceId, OwnershipFilter,
};
use serde_json::Value;
use tokio::sync::Notify;
use tokio_util::sync::CancellationToken;
use toolkit_db::Db;
use toolkit_security::SecurityContext;
use uuid::Uuid;

/// A consumer without a sign of life for so long has ended. An idle one joins again every
/// minute.
const SILENCE: Duration = Duration::from_secs(180);
/// How long joining the group may take.
const JOIN: Duration = Duration::from_secs(5);

/// Where a gear keeps the id of its consumer group.
#[async_trait]
pub trait GroupStore: Send + Sync {
    /// The group stored under `name`.
    ///
    /// # Errors
    /// The store failed.
    async fn consumer_group(&self, name: &str) -> anyhow::Result<Option<Uuid>>;

    /// Stores `group_id` under `name` in place of `known` and returns the one in effect:
    /// another server may have stored its own first.
    ///
    /// # Errors
    /// The store failed.
    async fn keep_consumer_group(
        &self,
        name: &str,
        known: Option<Uuid>,
        group_id: Uuid,
    ) -> anyhow::Result<Uuid>;
}

/// Who consumes, and as what.
pub struct Consumer<'a> {
    /// Name of the gear at the broker.
    pub agent: &'static str,
    /// GTS id of the consumer group.
    pub group: &'static str,
    /// The gear's own identity, of the root tenant; the group belongs to it.
    pub identity: &'a SecurityContext,
    /// The gear's database, with the table of the consumer positions.
    pub db: &'a Db,
    /// Keeps the group.
    pub groups: &'a dyn GroupStore,
}

/// A running consumer.
pub struct Running {
    handle: ConsumerHandle,
    pulse: Arc<Pulse>,
}

impl Running {
    /// Whether the consumer has ended without being told: its SDK gives no other sign.
    #[must_use]
    pub fn is_dead(&self) -> bool {
        self.pulse.last().elapsed() > SILENCE
    }

    /// Stops it.
    pub async fn stop(self) {
        if let Err(err) = self.handle.stop().await {
            tracing::warn!(error = %err, "the event consumer did not stop cleanly");
        }
    }
}

impl Consumer<'_> {
    /// Joins the gear's consumer group and gives the events of `interests` in every
    /// organization to `handler`, from the first one the broker still has. Returns once the
    /// group is joined: a consumer that cannot join, because the broker does not know the
    /// topics yet, ends without a word.
    ///
    /// # Errors
    /// The broker or the database does not answer, or the group cannot be joined.
    pub async fn start<H>(
        &self,
        broker: Arc<dyn EventBrokerApi>,
        interests: Vec<SubscriptionInterest>,
        handler: H,
    ) -> anyhow::Result<Running>
    where
        H: TxEventHandler<Value, LocalDbOffsetManager> + 'static,
    {
        let group = self.join_group(broker.as_ref()).await?;
        let pulse = Arc::new(Pulse::new());
        let handle = ConsumerBuilder::new(broker)
            .group(ConsumerGroupRef::existing(group))
            .client_agent(self.agent)
            .security_context(self.identity.clone())
            .subject_tenant(self.identity.subject_tenant_id())
            .ownership_filter(OwnershipFilter::TenantSubtreeIncluded)
            .barrier_mode(BarrierMode::Ignore)
            .subscription_interests(interests)
            .profile(ConsumerProfile::default_profile())
            .retry(ConsumerRetry {
                base_delay: Duration::from_millis(200),
                max_delay: Duration::from_secs(10),
            })
            .register_listener(Listener(Arc::clone(&pulse)))
            .offset_manager(LocalDbOffsetManager::new(
                self.db.clone(),
                Fallback::Earliest,
            ))
            .handler(handler)
            .start()
            .await?;
        let running = Running { handle, pulse };
        if let Err(err) = running.pulse.joined().await {
            running.stop().await;
            return Err(err);
        }
        Ok(running)
    }

    /// The stored group, or a new one when the broker does not know it.
    async fn join_group(&self, broker: &dyn EventBrokerApi) -> anyhow::Result<ConsumerGroupId> {
        let known = self.groups.consumer_group(self.group).await?;
        if let Some(known) = known {
            let id = ConsumerGroupId::new(known);
            match broker.get_consumer_group(self.identity, &id).await {
                Ok(_) => return Ok(id),
                Err(EventBrokerError::ConsumerGroupNotFound { .. }) => {
                    tracing::warn!("the consumer group is gone; events are read from the start");
                }
                Err(err) => return Err(err.into()),
            }
        }
        let request = CreateConsumerGroupRequest {
            client_agent: self.agent.to_owned(),
            description: Some(self.group.to_owned()),
        };
        let created = broker
            .create_consumer_group(self.identity, request)
            .await?
            .id;
        let kept = self
            .groups
            .keep_consumer_group(self.group, known, created.as_uuid())
            .await?;
        Ok(ConsumerGroupId::new(kept))
    }
}

/// The event `types` of `topic`.
///
/// # Errors
/// An invalid GTS id.
pub fn interest(topic: &str, types: &[&str]) -> anyhow::Result<SubscriptionInterest> {
    let types = types
        .iter()
        .map(|id| GtsIdPattern::try_new(id))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(SubscriptionInterest::builder()
        .topic(GtsInstanceId::try_new(topic)?)
        .types(types)
        .build()?)
}

/// Replaces a consumer that has ended by one from `start`, looking every `interval`, until
/// `cancel`.
pub async fn keep<F>(
    mut consumer: Running,
    interval: Duration,
    cancel: &CancellationToken,
    start: impl Fn() -> F,
) where
    F: Future<Output = anyhow::Result<Running>>,
{
    while cancel
        .run_until_cancelled(tokio::time::sleep(interval))
        .await
        .is_some()
    {
        if !consumer.is_dead() {
            continue;
        }
        tracing::warn!("the event consumer has ended and is started again");
        consumer.stop().await;
        // However long the broker takes.
        consumer = loop {
            match cancel.run_until_cancelled(start()).await {
                None => return,
                Some(Ok(started)) => break started,
                Some(Err(err)) => tracing::error!(error = %err, "no event consumer"),
            }
        };
    }
    consumer.stop().await;
}

/// The signs of life of a consumer.
struct Pulse {
    /// When it last did anything.
    last: Mutex<Instant>,
    /// Woken when it has joined its group.
    joined: Notify,
}

impl Pulse {
    fn new() -> Self {
        Self {
            last: Mutex::new(Instant::now()),
            joined: Notify::new(),
        }
    }

    fn last(&self) -> Instant {
        *self.last.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn beat(&self) {
        *self.last.lock().unwrap_or_else(PoisonError::into_inner) = Instant::now();
    }

    async fn joined(&self) -> anyhow::Result<()> {
        tokio::time::timeout(JOIN, self.joined.notified())
            .await
            .map_err(|_| anyhow::anyhow!("the consumer group was not joined"))
    }
}

struct Listener(Arc<Pulse>);

#[async_trait]
impl ConsumerRuntimeListener for Listener {
    async fn on_consumer_event(&self, event: &ConsumerRuntimeEvent) -> Result<(), ConsumerError> {
        self.0.beat();
        match event {
            ConsumerRuntimeEvent::SubscriptionStarted { .. } => self.0.joined.notify_one(),
            ConsumerRuntimeEvent::HandlerFailed { topic, error, .. } => {
                tracing::warn!(%topic, error, "an event was not applied and is tried again");
            }
            _ => {}
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use event_broker_sdk::SubscriptionId;

    use super::*;

    #[tokio::test(start_paused = true)]
    async fn a_consumer_has_joined_when_its_subscription_starts() {
        let pulse = Arc::new(Pulse::new());
        let listener = Listener(Arc::clone(&pulse));
        let consumer_group = ConsumerGroupId::new(Uuid::nil());
        let joining = ConsumerRuntimeEvent::SubscriptionJoining { consumer_group };
        listener.on_consumer_event(&joining).await.unwrap();
        assert!(pulse.joined().await.is_err());

        let started = ConsumerRuntimeEvent::SubscriptionStarted {
            consumer_group,
            subscription: SubscriptionId(Uuid::nil()),
            assigned: Vec::new(),
        };
        listener.on_consumer_event(&started).await.unwrap();
        assert!(pulse.joined().await.is_ok());
    }
}
