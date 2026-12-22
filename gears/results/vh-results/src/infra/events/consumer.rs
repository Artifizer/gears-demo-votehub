//! The consumer of Ballot Box's `accepted` and of the election lifecycle (ADR-0011).
//!
//! The position in the log is stored with the figures an event changed, so after a
//! restart the engine goes on where it stopped (VH-RES-015).
//!
//! Event Broker does not serve named consumer groups yet (PG-08), so the gear creates one
//! group without a name, stores its id and joins it again after every restart.

use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use async_trait::async_trait;
use event_broker_sdk::consumer::{
    ConsumerGroupRef, ConsumerHandle, ConsumerProfile, ConsumerRetry, ConsumerRuntimeEvent,
    ConsumerRuntimeListener, Delivery, Fallback, HandlerOutcome, LocalDbOffsetManager,
    SubscriptionInterest, TxCommitHandle, TxEventHandler,
};
use event_broker_sdk::{
    BarrierMode, ConsumerBuilder, ConsumerError, ConsumerGroupId, CreateConsumerGroupRequest,
    EventBrokerApi, EventBrokerError, EventV1, GtsIdPattern, GtsInstanceId, OwnershipFilter,
    Sequence,
};
use serde::Deserialize;
use serde_json::Value;
use tokio::sync::Notify;
use toolkit_db::{Db, DbTx};
use toolkit_security::SecurityContext;
use uuid::Uuid;
use vh_ballot_box_sdk::gts::{BALLOTS_TOPIC, events as ballots};
use vh_ballot_box_sdk::models::Choice;
use vh_elections_sdk::gts::{LIFECYCLE_TOPIC, events as elections};
use vh_results_sdk::gts::CONSUMER_GROUP;

use super::sink::SOURCE;
use crate::domain::Engine;
use crate::domain::engine::{Fact, Happened};
use crate::domain::ports::{Change, Recorder, StoreError};
use crate::infra::storage::{InTransaction, SqlResultsStore};

/// A consumer without a sign of life for so long has ended. An idle one joins again every
/// minute.
const SILENCE: Duration = Duration::from_secs(180);

type Commit = TxCommitHandle<LocalDbOffsetManager>;

/// What the consumer needs.
pub struct Consumption {
    /// Applies the events.
    pub engine: Arc<Engine>,
    /// Holds the figures and the position.
    pub store: SqlResultsStore,
    /// The database of `store`.
    pub db: Db,
    /// The gear's own identity; the group belongs to it.
    pub identity: SecurityContext,
    /// Woken after an event changed something.
    pub changed: Arc<Notify>,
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

impl Consumption {
    /// Joins the gear's consumer group and starts to consume.
    ///
    /// # Errors
    /// The broker or the database does not answer.
    pub async fn start(&self, broker: Arc<dyn EventBrokerApi>) -> anyhow::Result<Running> {
        let group = self.group(broker.as_ref()).await?;
        let pulse = Arc::new(Pulse(Mutex::new(Instant::now())));
        let handle = ConsumerBuilder::new(broker)
            .group(ConsumerGroupRef::existing(group))
            .client_agent(SOURCE)
            .security_context(self.identity.clone())
            .subject_tenant(self.identity.subject_tenant_id())
            .ownership_filter(OwnershipFilter::TenantSubtreeIncluded)
            .barrier_mode(BarrierMode::Ignore)
            .subscription_interests(interests()?)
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
            .handler(Handler {
                engine: Arc::clone(&self.engine),
                store: self.store.clone(),
                changed: Arc::clone(&self.changed),
            })
            .start()
            .await?;
        Ok(Running { handle, pulse })
    }

    /// The stored group, or a new one when the broker does not know it.
    async fn group(&self, broker: &dyn EventBrokerApi) -> anyhow::Result<ConsumerGroupId> {
        let known = self
            .store
            .consumer_group(CONSUMER_GROUP)
            .await
            .map_err(|err| unavailable(&err))?;
        if let Some(known) = known {
            let id = ConsumerGroupId::new(known);
            match broker.get_consumer_group(&self.identity, &id).await {
                Ok(_) => return Ok(id),
                Err(EventBrokerError::ConsumerGroupNotFound { .. }) => {
                    tracing::warn!("the consumer group is gone; events are read from the start");
                }
                Err(err) => return Err(err.into()),
            }
        }
        let request = CreateConsumerGroupRequest {
            client_agent: SOURCE.to_owned(),
            description: Some(CONSUMER_GROUP.to_owned()),
        };
        let created = broker
            .create_consumer_group(&self.identity, request)
            .await?
            .id;
        let kept = self
            .store
            .keep_consumer_group(CONSUMER_GROUP, known, created.as_uuid())
            .await
            .map_err(|err| unavailable(&err))?;
        Ok(ConsumerGroupId::new(kept))
    }
}

fn unavailable(err: &StoreError) -> anyhow::Error {
    anyhow::anyhow!("results store: {err:?}")
}

fn interests() -> anyhow::Result<[SubscriptionInterest; 2]> {
    let interest = |topic: &str, types: &[&str]| -> anyhow::Result<SubscriptionInterest> {
        let types = types
            .iter()
            .map(|id| GtsIdPattern::try_new(id))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(SubscriptionInterest::builder()
            .topic(GtsInstanceId::try_new(topic)?)
            .types(types)
            .build()?)
    };
    Ok([
        interest(BALLOTS_TOPIC, &[ballots::ACCEPTED])?,
        interest(
            LIFECYCLE_TOPIC,
            &[elections::OPENED, elections::CLOSED, elections::RELEASED],
        )?,
    ])
}

/// When the consumer last did anything.
struct Pulse(Mutex<Instant>);

impl Pulse {
    fn last(&self) -> Instant {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn beat(&self) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = Instant::now();
    }
}

struct Listener(Arc<Pulse>);

#[async_trait]
impl ConsumerRuntimeListener for Listener {
    async fn on_consumer_event(&self, event: &ConsumerRuntimeEvent) -> Result<(), ConsumerError> {
        self.0.beat();
        if let ConsumerRuntimeEvent::HandlerFailed { topic, error, .. } = event {
            tracing::warn!(%topic, error, "an event was not applied and is tried again");
        }
        Ok(())
    }
}

struct Handler {
    engine: Arc<Engine>,
    store: SqlResultsStore,
    changed: Arc<Notify>,
}

#[async_trait]
impl TxEventHandler<Value, LocalDbOffsetManager> for Handler {
    async fn handle(
        &self,
        event: EventV1<Value>,
        _delivery: &Delivery,
        commit: Commit,
    ) -> Result<HandlerOutcome, ConsumerError> {
        let retry = |reason: String| Ok(HandlerOutcome::Retry { reason });
        let Some(offset) = event.sequence() else {
            return retry("the event has no sequence".to_owned());
        };
        let with_position = WithPosition {
            store: &self.store,
            position: Arc::new(PositionWrite { commit, offset }),
        };
        let applied = if let Some(happened) = happened(&event) {
            self.engine.apply(&with_position, &happened).await
        } else {
            // Read again it would be no better.
            tracing::error!(event_id = %event.id(), "an event is not readable and is skipped");
            Ok(false)
        };
        match applied {
            Ok(true) => self.changed.notify_one(),
            Ok(false) => {
                if let Err(err) = with_position.pass().await {
                    return retry(format!("{err:?}"));
                }
            }
            Err(err) => return retry(err.to_string()),
        }
        Ok(HandlerOutcome::Success)
    }
}

/// Writes the consumer's position in the transaction of the change.
struct PositionWrite {
    commit: Commit,
    offset: Sequence,
}

#[async_trait]
impl InTransaction for PositionWrite {
    async fn write(&self, tx: &DbTx<'_>) -> Result<(), StoreError> {
        self.commit
            .commit_offset_in_tx(tx, self.offset)
            .await
            .map_err(|err| StoreError::Failed(format!("consumer position: {err}")))
    }
}

struct WithPosition<'a> {
    store: &'a SqlResultsStore,
    position: Arc<PositionWrite>,
}

impl WithPosition<'_> {
    /// Moves on without a change.
    async fn pass(&self) -> Result<bool, StoreError> {
        self.store
            .write(None, Some(Arc::clone(&self.position) as _))
            .await
    }
}

#[async_trait]
impl Recorder for WithPosition<'_> {
    async fn record(&self, change: Change) -> Result<bool, StoreError> {
        self.store
            .write(Some(change), Some(Arc::clone(&self.position) as _))
            .await
    }
}

/// The data of `accepted`, as Ballot Box declares it.
#[derive(Deserialize)]
struct Accepted {
    #[serde(default)]
    choices: Vec<AcceptedChoice>,
}

#[derive(Deserialize)]
struct AcceptedChoice {
    question_id: Uuid,
    choice: Value,
}

/// What an event says; none when it is not one of ours. Nothing of its data is logged.
fn happened(event: &EventV1<Value>) -> Option<Happened> {
    let fact = match event.event_type().as_ref() {
        ballots::ACCEPTED => {
            let data = Accepted::deserialize(event.data()?).ok()?;
            Fact::Accepted(
                data.choices
                    .into_iter()
                    .map(|choice| Choice {
                        question_id: choice.question_id,
                        value: choice.choice,
                    })
                    .collect(),
            )
        }
        elections::OPENED => Fact::Opened,
        elections::CLOSED => Fact::Closed,
        elections::RELEASED => Fact::Released,
        _ => return None,
    };
    Some(Happened {
        event_id: event.id(),
        election_id: event.subject().parse().ok()?,
        at: event.occurred_at(),
        fact,
    })
}

#[cfg(test)]
#[path = "consumer_tests.rs"]
mod consumer_tests;
