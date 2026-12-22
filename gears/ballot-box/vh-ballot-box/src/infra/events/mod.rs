//! Events of Ballot Box (DESIGN §11.1): `accepted` on the `ballot_box.ballots` topic,
//! one per ballot, through the transactional outbox. An open ballot's event carries its
//! choices, never its voter; a secret ballot's event carries neither (ADR-0006).
//!
//! The gear consumes nothing: Election Manager is asked about the election at each ballot.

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
use vh_ballot_box_sdk::gts::{BALLOTS_TOPIC, events};
use vh_elections_sdk::gts::ELECTION_TYPE;

use crate::domain::ports::{Ballot, StoreError};

/// Name of the gear at the broker and of its outbox queue.
const SOURCE: &str = "vh-ballot-box";
/// Partitions of the outbox queue. Events of one election share a partition.
const PARTITIONS: u16 = 4;

/// Records an accepted ballot in the transaction that stores it.
#[async_trait]
pub trait EventSink: Send + Sync {
    /// Writes the event of `ballot` in `tx`. The wakes start its delivery once the
    /// transaction is committed.
    async fn accepted(&self, tx: &DbTx<'_>, ballot: &Ballot) -> Result<Vec<Wake>, StoreError>;
}

/// [`EventSink`] on Event Broker's outbox producer, which exists once the broker runs.
#[derive(Default)]
pub struct BrokerSink(OnceLock<OutboxProducer>);

impl BrokerSink {
    /// Whether events can be recorded.
    pub fn is_started(&self) -> bool {
        self.0.get().is_some()
    }

    /// Registers the gear's topic and type and starts delivering the outbox of `db`.
    ///
    /// # Errors
    /// The broker is not up yet, or refuses the topic.
    pub async fn start(
        &self,
        broker: Arc<dyn EventBrokerApi>,
        db: Db,
        identity: SecurityContext,
    ) -> anyhow::Result<OutboxProducerHandle> {
        let setup = OutboxSetup::builder()
            .broker(broker)
            .db(db.clone())
            .security_context(identity)
            .source(SOURCE)
            .registration(OutboxRegistration::managed(ProducerMode::Chained, SOURCE))
            .topics([BALLOTS_TOPIC])
            .event_type_patterns([events::ACCEPTED])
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
    async fn accepted(&self, tx: &DbTx<'_>, ballot: &Ballot) -> Result<Vec<Wake>, StoreError> {
        let producer = self.0.get().ok_or(StoreError::NotReady)?;
        let wake = producer
            .enqueue_batch(tx, vec![event(ballot)?])
            .await
            .map_err(|_| StoreError::Failed("the outbox refused the event".to_owned()))?;
        Ok(vec![wake])
    }
}

/// The event of a ballot, with the data its GTS type declares.
fn event(ballot: &Ballot) -> Result<EventV1<Value>, StoreError> {
    let mut data = json!({"election_id": ballot.election_id, "secret": ballot.secret});
    if !ballot.secret {
        data["choices"] = ballot
            .choices
            .iter()
            .map(|choice| json!({"question_id": choice.question_id, "choice": choice.value}))
            .collect();
    }
    EventV1::builder_for(GtsTypeId::new(events::ACCEPTED), data)
        .subject_tenant(ballot.owner_tenant_id)
        .subject(ballot.election_id.to_string())
        .subject_type_of(GtsTypeId::new(ELECTION_TYPE))
        .build()
        .map_err(|_| StoreError::Failed("the event of a ballot is invalid".to_owned()))
}

#[cfg(test)]
#[path = "events_tests.rs"]
mod events_tests;
