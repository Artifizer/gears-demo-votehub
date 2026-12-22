//! Events of Election Manager (DESIGN §11), produced through the transactional outbox:
//! `elections.lifecycle` (`scheduled`, `unscheduled`, `opened`, `closed`, `released`) and
//! `elections.invitations` (`invited`, one per voter at opening).
//!
//! The gear consumes nothing: a release asks Results Engine for the outcome, and plan
//! changes reach the voter limits through the scheduler.

use std::sync::{Arc, OnceLock};

use async_trait::async_trait;
use event_broker_sdk::api::ProducerMode;
use event_broker_sdk::producer::{
    OutboxProducer, OutboxProducerHandle, OutboxRegistration, OutboxSetup,
};
use event_broker_sdk::{EventBrokerApi, EventV1, GtsTypeId};
use serde_json::{Value, json};
use toolkit_db::outbox::{Outbox, Partitions, Wake};
use toolkit_db::{Db, DbTx};
use toolkit_security::SecurityContext;
use vh_elections_sdk::gts::{ELECTION_TYPE, INVITATIONS_TOPIC, LIFECYCLE_TOPIC, events};
use vh_elections_sdk::models::Election;

use crate::domain::ports::{Notice, StoreError};

/// Name of the gear at the broker and of its outbox queue.
const SOURCE: &str = "vh-elections";
/// Partitions of the outbox queue. Events of one election share a partition, so their
/// order is kept.
const PARTITIONS: u16 = 4;
/// Events written with one statement.
const BATCH: usize = 200;

/// Records notices in the transaction of the change they announce.
#[async_trait]
pub trait EventSink: Send + Sync {
    /// Writes the events of `notices` about `election` in `tx`. The wakes start their
    /// delivery once the transaction is committed.
    async fn record(
        &self,
        tx: &DbTx<'_>,
        election: &Election,
        notices: &[Notice],
    ) -> Result<Vec<Wake>, StoreError>;
}

/// [`EventSink`] on Event Broker's outbox producer, which exists once the broker runs.
#[derive(Default)]
pub struct BrokerSink(OnceLock<OutboxProducer>);

impl BrokerSink {
    /// Whether events can be recorded.
    pub fn is_started(&self) -> bool {
        self.0.get().is_some()
    }

    /// Registers the gear's topics and types and starts delivering the outbox of `db`.
    ///
    /// # Errors
    /// The broker is not up yet, or refuses the topics.
    pub async fn start(
        &self,
        broker: Arc<dyn EventBrokerApi>,
        db: Db,
        identity: SecurityContext,
    ) -> anyhow::Result<OutboxProducerHandle> {
        let types = [
            events::SCHEDULED,
            events::UNSCHEDULED,
            events::OPENED,
            events::CLOSED,
            events::RELEASED,
            events::INVITED,
        ];
        let setup = OutboxSetup::builder()
            .broker(broker)
            .db(db.clone())
            .security_context(identity)
            .source(SOURCE)
            .registration(OutboxRegistration::managed(ProducerMode::Chained, SOURCE))
            .topics([LIFECYCLE_TOPIC, INVITATIONS_TOPIC])
            .event_type_patterns(types)
            .queue(SOURCE, Partitions::of(PARTITIONS))
            .build()
            .await?;
        let handle = setup.start(Outbox::builder(db)).await?;
        anyhow::ensure!(
            self.0.set(handle.producer().clone()).is_ok(),
            "the event outbox started twice"
        );
        Ok(handle)
    }
}

#[async_trait]
impl EventSink for BrokerSink {
    async fn record(
        &self,
        tx: &DbTx<'_>,
        election: &Election,
        notices: &[Notice],
    ) -> Result<Vec<Wake>, StoreError> {
        if notices.is_empty() {
            return Ok(Vec::new());
        }
        let producer = self.0.get().ok_or(StoreError::NotReady)?;
        let mut wakes = Vec::new();
        for batch in notices.chunks(BATCH) {
            let batch = batch
                .iter()
                .map(|notice| event(election, *notice))
                .collect::<Result<Vec<_>, _>>()?;
            wakes.push(
                producer
                    .enqueue_batch(tx, batch)
                    .await
                    .map_err(|err| StoreError::Failed(format!("outbox: {err}")))?,
            );
        }
        Ok(wakes)
    }
}

/// The event of a notice, with the data its GTS type declares.
fn event(election: &Election, notice: Notice) -> Result<EventV1<Value>, StoreError> {
    let id = election.id;
    let (event_type, data) = match notice {
        Notice::Scheduled => (
            events::SCHEDULED,
            json!({
                "election_id": id,
                "title": election.title,
                "secrecy": election.secrecy,
                "opens_at": election.opens_at,
                "closes_at": election.closes_at,
            }),
        ),
        Notice::Unscheduled => (events::UNSCHEDULED, json!({"election_id": id})),
        Notice::Opened => (
            events::OPENED,
            json!({
                "election_id": id,
                "eligible_count": election.eligible_count.unwrap_or_default(),
                "closes_at": election.closes_at,
            }),
        ),
        Notice::Closed => (
            events::CLOSED,
            json!({"election_id": id, "closed_at": election.updated_at}),
        ),
        Notice::Released(totals) => (
            events::RELEASED,
            json!({
                "election_id": id,
                "accepted_total": totals.accepted,
                "eligible_total": totals.eligible,
                "quorum_met": totals.quorum_met,
            }),
        ),
        Notice::Invited(_) => (
            events::INVITED,
            json!({
                "election_id": id,
                "title": election.title,
                "closes_at": election.closes_at,
            }),
        ),
    };
    let mut event = EventV1::builder_for(GtsTypeId::new(event_type), data)
        .subject_tenant(election.owner_tenant_id)
        .subject(id.to_string())
        .subject_type_of(GtsTypeId::new(ELECTION_TYPE));
    if let Notice::Invited(voter) = notice {
        event = event.subject_owner(voter);
    }
    event
        .build()
        .map_err(|err| StoreError::Failed(format!("event: {err}")))
}

#[cfg(test)]
#[path = "events_tests.rs"]
mod events_tests;
