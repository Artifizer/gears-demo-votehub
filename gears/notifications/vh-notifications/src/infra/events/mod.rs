//! The consumer of the election lifecycle, the invitations and the released results
//! (DESIGN §11.1, ADR-0011). The gear publishes no events.
//!
//! The position in the log is stored with what an event led to, so after a restart every
//! event leads to its deliveries and mails once.

use std::sync::Arc;

use async_trait::async_trait;
use chrono::{DateTime, Utc};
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
use vh_elections_sdk::gts::{INVITATIONS_TOPIC, LIFECYCLE_TOPIC, events as elections};
use vh_gear_support::consumer::{Consumer, Running, interest};
use vh_notifications_sdk::gts::CONSUMER_GROUP;
use vh_results_sdk::gts::{OUTCOMES_TOPIC, events as results};

use super::storage::{InTransaction, SqlNotificationStore};
use crate::domain::Dispatcher;
use crate::domain::dispatch::{Fact, Happened};
use crate::domain::ports::{Effects, Recorder, StoreError};
use crate::domain::rules::EVENT_TYPES;

/// Name of the gear at the broker.
const AGENT: &str = "vh-notifications";

type Commit = TxCommitHandle<LocalDbOffsetManager>;

/// What the consumer needs.
pub struct Consumption {
    /// Handles the events.
    pub dispatcher: Arc<Dispatcher>,
    /// Holds the deliveries, the messages and the position.
    pub store: SqlNotificationStore,
    /// The database of `store`.
    pub db: Db,
    /// The gear's own identity; the group belongs to it.
    pub identity: SecurityContext,
    /// Woken when there is something to send.
    pub added: Arc<Notify>,
}

impl Consumption {
    /// Joins the gear's consumer group and starts to consume.
    ///
    /// # Errors
    /// The broker or the database does not answer.
    pub async fn start(&self, broker: Arc<dyn EventBrokerApi>) -> anyhow::Result<Running> {
        let handler = Handler {
            dispatcher: Arc::clone(&self.dispatcher),
            store: self.store.clone(),
            added: Arc::clone(&self.added),
        };
        Consumer {
            agent: AGENT,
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
        interest(LIFECYCLE_TOPIC, &EVENT_TYPES)?,
        interest(INVITATIONS_TOPIC, &[elections::INVITED])?,
        interest(OUTCOMES_TOPIC, &[results::RELEASED_TO_VOTER])?,
    ])
}

struct Handler {
    dispatcher: Arc<Dispatcher>,
    store: SqlNotificationStore,
    added: Arc<Notify>,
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
        let recorded = if let Some(happened) = happened(&event) {
            let now = Utc::now();
            self.dispatcher.apply(&with_position, &happened, now).await
        } else {
            // Read again it would be no better.
            tracing::error!(event_id = %event.id(), "an event is not readable and is skipped");
            Ok(false)
        };
        match recorded {
            Ok(true) => self.added.notify_one(),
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

/// Writes the consumer's position in the transaction of the deliveries and messages.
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
    store: &'a SqlNotificationStore,
    position: Arc<PositionWrite>,
}

impl WithPosition<'_> {
    /// Moves on without anything to send.
    async fn pass(&self) -> Result<bool, StoreError> {
        let position = Arc::clone(&self.position) as _;
        self.store.write(None, Some(position)).await
    }
}

#[async_trait]
impl Recorder for WithPosition<'_> {
    async fn record(&self, effects: Effects) -> Result<bool, StoreError> {
        let position = Arc::clone(&self.position) as _;
        self.store.write(Some(effects), Some(position)).await
    }
}

/// The data of `invited`, as Election Manager declares it.
#[derive(Deserialize)]
struct Invited {
    title: String,
    closes_at: DateTime<Utc>,
}

/// What an event says; none when it is not one of ours.
fn happened(event: &EventV1<Value>) -> Option<Happened> {
    let event_type = event.event_type().as_ref();
    let fact = match event_type {
        elections::OPENED | elections::CLOSED | elections::RELEASED => Fact::Lifecycle {
            event_type: event_type.to_owned(),
            data: event.data()?.as_object()?.clone(),
            ended: event_type != elections::OPENED,
        },
        elections::INVITED => {
            let data = Invited::deserialize(event.data()?).ok()?;
            Fact::Invited {
                voter: event.subject_owner()?,
                title: data.title,
                closes_at: data.closes_at,
            }
        }
        results::RELEASED_TO_VOTER => Fact::Released {
            voter: event.subject_owner()?,
        },
        _ => return None,
    };
    Some(Happened {
        event_id: event.id(),
        election_id: event.subject().parse().ok()?,
        tenant_id: event.subject_tenant(),
        at: event.occurred_at(),
        fact,
    })
}

#[cfg(test)]
#[path = "events_tests.rs"]
mod events_tests;
