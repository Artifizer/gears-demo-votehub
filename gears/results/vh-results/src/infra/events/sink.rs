//! Published events: `turnout_updated`, `tally_updated` and `public_tally_updated` on
//! `results.live`, `reconciled` and `released_to_voter` on `results.outcomes`. They carry
//! sums only; for a secret ballot not even those (VH-LIVE-004).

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
use vh_elections_sdk::gts::ELECTION_TYPE;
use vh_results_sdk::gts::{LIVE_TOPIC, OUTCOMES_TOPIC, events};

use crate::domain::ports::{Figures, Notice, StoreError};

/// Name of the gear at the broker and of its outbox queue.
pub const SOURCE: &str = "vh-results";
/// Partitions of the outbox queue. Events of one election share a partition.
const PARTITIONS: u16 = 4;
/// Events written with one statement.
const BATCH: usize = 200;

/// Records notices in the transaction of the change they announce.
#[async_trait]
pub trait EventSink: Send + Sync {
    /// Writes the events of `notices` about `figures` in `tx`. The wakes start their
    /// delivery once the transaction is committed.
    async fn record(
        &self,
        tx: &DbTx<'_>,
        figures: &Figures,
        notices: &[Notice],
    ) -> Result<Vec<Wake>, StoreError>;
}

/// [`EventSink`] on Event Broker's outbox producer, which exists once the broker runs.
#[derive(Default)]
pub struct BrokerSink(OnceLock<OutboxProducer>);

impl BrokerSink {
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
            events::TURNOUT_UPDATED,
            events::TALLY_UPDATED,
            events::PUBLIC_TALLY_UPDATED,
            events::RECONCILED,
            events::RELEASED_TO_VOTER,
        ];
        let setup = OutboxSetup::builder()
            .broker(broker)
            .db(db.clone())
            .security_context(identity)
            .source(SOURCE)
            .registration(OutboxRegistration::managed(ProducerMode::Chained, SOURCE))
            .topics([LIVE_TOPIC, OUTCOMES_TOPIC])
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
        figures: &Figures,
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
                .map(|notice| event(figures, *notice))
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
fn event(figures: &Figures, notice: Notice) -> Result<EventV1<Value>, StoreError> {
    let id = figures.election_id;
    let tallies = || {
        let tallies = figures.tallies.iter().map(
            |tally| json!({"question_id": tally.question_id, "counts": tally.outcome["counts"]}),
        );
        json!({"election_id": id, "seq": figures.seq, "tallies": tallies.collect::<Vec<_>>()})
    };
    let (event_type, data) = match notice {
        Notice::Turnout => (
            events::TURNOUT_UPDATED,
            json!({
                "election_id": id,
                "seq": figures.seq,
                "accepted": figures.participated,
                "eligible": figures.eligible,
            }),
        ),
        Notice::Tally => (events::TALLY_UPDATED, tallies()),
        Notice::PublicTally => (events::PUBLIC_TALLY_UPDATED, tallies()),
        Notice::Reconciled => (
            events::RECONCILED,
            json!({
                "election_id": id,
                "status": if figures.reconciled.is_some_and(|totals| totals.matched) {
                    "matched"
                } else {
                    "mismatched"
                },
                "accepted_total": figures.participated,
                "eligible_total": figures.eligible,
                "quorum_met": figures.participated >= figures.quorum_votes,
            }),
        ),
        Notice::ReleasedTo(_) => (events::RELEASED_TO_VOTER, json!({"election_id": id})),
    };
    let mut event = EventV1::builder_for(GtsTypeId::new(event_type), data)
        .subject_tenant(figures.owner_tenant_id)
        .subject(id.to_string())
        .subject_type_of(GtsTypeId::new(ELECTION_TYPE));
    if let Notice::ReleasedTo(voter) = notice {
        event = event.subject_owner(voter);
    }
    event
        .build()
        .map_err(|err| StoreError::Failed(format!("event: {err}")))
}

#[cfg(test)]
#[path = "sink_tests.rs"]
mod sink_tests;
