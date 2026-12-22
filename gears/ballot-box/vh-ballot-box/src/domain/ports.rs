//! What the domain needs from storage, Election Manager and the voting methods.

use async_trait::async_trait;
use chrono::{DateTime, NaiveDate, Utc};
use serde_json::Value;
use toolkit_canonical_errors::CanonicalError;
use toolkit_macros::domain_model;
use toolkit_security::{AccessScope, SecurityContext};
use uuid::Uuid;
use vh_ballot_box_sdk::models::{Choice, SealedBallot};
use vh_elections_sdk::models::{Election, VotingView};

/// Why the store could not answer.
#[domain_model]
#[derive(Debug)]
pub enum StoreError {
    /// Events cannot be recorded yet: the broker is still starting.
    NotReady,
    /// The database or the outbox failed. The text never holds a choice.
    Failed(String),
}

impl From<StoreError> for CanonicalError {
    fn from(err: StoreError) -> Self {
        match err {
            StoreError::NotReady => Self::service_unavailable().create(),
            StoreError::Failed(err) => Self::internal(format!("ballot store: {err}")).create(),
        }
    }
}

/// Why a ballot was not stored.
#[domain_model]
#[derive(Debug)]
pub enum CastError {
    /// The voter has a ballot in this election.
    AlreadyVoted,
    /// The election has as many ballots as its plan allows.
    LimitReached,
    /// See [`StoreError`].
    Store(StoreError),
}

impl From<StoreError> for CastError {
    fn from(err: StoreError) -> Self {
        Self::Store(err)
    }
}

/// A validated ballot, ready to be stored. No `Debug`: it joins the voter and the
/// choices, which the store then keeps apart.
#[domain_model]
#[derive(Clone)]
pub struct Ballot {
    /// The election.
    pub election_id: Uuid,
    /// Tenant that owns it.
    pub owner_tenant_id: Uuid,
    /// Whether the voter and the choices must never be stored together.
    pub secret: bool,
    /// Most ballots the plan allows.
    pub voter_limit: Option<u32>,
    /// Id of the participation; the receipt is made from it.
    pub participation_id: Uuid,
    /// Who votes.
    pub voter_id: Uuid,
    /// One choice per question.
    pub choices: Vec<Choice>,
    /// When.
    pub cast_at: DateTime<Utc>,
}

/// That somebody voted, as stored.
#[domain_model]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Voted {
    /// Id of the participation.
    pub id: Uuid,
    /// The election.
    pub election_id: Uuid,
    /// The day.
    pub cast_on: NaiveDate,
    /// The time, for open ballots.
    pub cast_at: Option<DateTime<Utc>>,
}

/// Which ballots an election has.
#[domain_model]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Counts {
    /// Voters who voted.
    pub participations: u64,
    /// Ballots stored.
    pub ballots: u64,
}

/// Participations and ballots.
#[async_trait]
pub trait BallotStore: Send + Sync {
    /// Stores the ballot, the participation and the event in one transaction.
    async fn cast(&self, scope: &AccessScope, ballot: Ballot) -> Result<(), CastError>;

    /// Whether `voter_id` voted in the election.
    async fn participation(
        &self,
        scope: &AccessScope,
        election_id: Uuid,
        voter_id: Uuid,
    ) -> Result<Option<Voted>, StoreError>;

    /// Up to `limit` participations of the voter, latest day first, after `after`.
    async fn participations(
        &self,
        scope: &AccessScope,
        voter_id: Uuid,
        after: Option<(NaiveDate, Uuid)>,
        limit: u64,
    ) -> Result<Vec<Voted>, StoreError>;

    /// The voter's own choices; only an open ballot can be found this way.
    async fn open_choices(
        &self,
        scope: &AccessScope,
        election_id: Uuid,
        voter_id: Uuid,
    ) -> Result<Option<Vec<Choice>>, StoreError>;

    /// Ballots accepted so far, as counted against the voter limit.
    async fn accepted(&self, scope: &AccessScope, election_id: Uuid) -> Result<u64, StoreError>;

    /// Rows stored for the election.
    async fn count(
        &self,
        scope: &AccessScope,
        election_id: Uuid,
        secret: bool,
    ) -> Result<Counts, StoreError>;

    /// Up to `limit` ballots in the order of their random ids, after `after`. Secret ballots
    /// may be read only once their election is over: reading the first page mixes them.
    async fn ballots(
        &self,
        scope: &AccessScope,
        election_id: Uuid,
        secret: bool,
        after: Option<Uuid>,
        limit: u64,
    ) -> Result<Vec<SealedBallot>, StoreError>;
}

/// Election Manager, asked in the caller's name.
#[async_trait]
pub trait Elections: Send + Sync {
    /// The election the caller may vote in.
    async fn for_voting(
        &self,
        ctx: &SecurityContext,
        election_id: Uuid,
    ) -> Result<VotingView, CanonicalError>;

    /// The election as staff and services see it.
    async fn get(
        &self,
        ctx: &SecurityContext,
        election_id: Uuid,
    ) -> Result<Election, CanonicalError>;
}

/// The voting method plugins.
pub trait Methods: Send + Sync {
    /// JSON Schema of a choice; none when no plugin serves the method.
    fn ballot_schema(&self, method_type: &str) -> Option<Value>;

    /// Checks a choice. The error names the rule it breaks, never the choice; none when
    /// no plugin serves the method.
    fn check(
        &self,
        method_type: &str,
        config: &Value,
        options: &[Uuid],
        choice: &Value,
    ) -> Option<Result<(), String>>;
}
