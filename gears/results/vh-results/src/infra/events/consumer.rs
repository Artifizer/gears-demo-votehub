//! The consumer of Ballot Box's `accepted` and of the election lifecycle (ADR-0011).
//!
//! The position in the log is stored with the figures an event changed, so after a
//! restart the engine goes on where it stopped (VH-RES-015).

use std::sync::Arc;

use async_trait::async_trait;
use event_broker_sdk::consumer::{
    Delivery, HandlerOutcome, LocalDbOffsetManager, SubscriptionInterest, TxCommitHandle,
    TxEventHandler,
};
use event_broker_sdk::{ConsumerError, EventBrokerApi, EventV1, Sequence};
use serde::Deserialize;
use serde_json::Value;
use tokio::sync::Notify;
use toolkit_db::{Db, DbTx};
use toolkit_security::SecurityContext;
use uuid::Uuid;
use vh_ballot_box_sdk::gts::{BALLOTS_TOPIC, events as ballots};
use vh_ballot_box_sdk::models::Choice;
use vh_elections_sdk::gts::{LIFECYCLE_TOPIC, events as elections};
use vh_gear_support::consumer::{Consumer, Running, interest};
use vh_results_sdk::gts::CONSUMER_GROUP;

use super::sink::SOURCE;
use crate::domain::Engine;
use crate::domain::engine::{Fact, Happened};
use crate::domain::ports::{Change, Recorder, StoreError};
use crate::infra::storage::{InTransaction, SqlResultsStore};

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

impl Consumption {
    /// Joins the gear's consumer group and starts to consume.
    ///
    /// # Errors
    /// The broker or the database does not answer.
    pub async fn start(&self, broker: Arc<dyn EventBrokerApi>) -> anyhow::Result<Running> {
        let handler = Handler {
            engine: Arc::clone(&self.engine),
            store: self.store.clone(),
            changed: Arc::clone(&self.changed),
        };
        Consumer {
            agent: SOURCE,
            group: CONSUMER_GROUP,
            identity: &self.identity,
            db: &self.db,
            groups: &self.store,
        }
        .start(broker, interests()?, handler)
        .await
    }
}

fn interests() -> anyhow::Result<Vec<SubscriptionInterest>> {
    Ok(vec![
        interest(BALLOTS_TOPIC, &[ballots::ACCEPTED])?,
        interest(
            LIFECYCLE_TOPIC,
            &[elections::OPENED, elections::CLOSED, elections::RELEASED],
        )?,
    ])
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
