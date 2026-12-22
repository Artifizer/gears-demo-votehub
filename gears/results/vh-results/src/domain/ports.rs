//! What the domain needs from storage, events, Election Manager, Ballot Box and the voting
//! methods.

use async_trait::async_trait;
use chrono::{DateTime, NaiveDate, Utc};
use serde_json::Value;
use toolkit_canonical_errors::CanonicalError;
use toolkit_macros::domain_model;
use toolkit_security::{AccessScope, SecurityContext};
use uuid::Uuid;
use vh_ballot_box_sdk::models::{BallotCounts, Choice};
use vh_elections_sdk::models::{Election, ElectionStatus, ResultsVisibility, Secrecy};
use vh_results_sdk::models::TurnoutHour;

/// Why the store could not answer.
#[domain_model]
#[derive(Debug)]
pub enum StoreError {
    /// Events cannot be recorded yet: the broker is still starting.
    NotReady,
    /// Someone else changed the election's figures since they were read.
    Changed,
    /// The database or the outbox failed. The text never holds a choice.
    Failed(String),
}

impl From<StoreError> for CanonicalError {
    fn from(err: StoreError) -> Self {
        match err {
            StoreError::NotReady | StoreError::Changed => Self::service_unavailable().create(),
            StoreError::Failed(err) => Self::internal(format!("results store: {err}")).create(),
        }
    }
}

/// Where an election is, as far as its results are concerned.
#[domain_model]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    /// Ballots are accepted.
    Open,
    /// Voting has ended.
    Closed,
    /// A manager released the results.
    Released,
}

/// The running tally of a question, with what its method needs to count.
#[domain_model]
#[derive(Debug, Clone, PartialEq)]
pub struct Tally {
    /// Question id.
    pub question_id: Uuid,
    /// Voting method plugin instance.
    pub method_type: String,
    /// The question's method settings.
    pub method_config: Value,
    /// Whether every ballot answers it.
    pub required: bool,
    /// Its options.
    pub options: Vec<Uuid>,
    /// The method's result so far.
    pub outcome: Value,
}

/// The totals compared after closing.
#[domain_model]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Reconciled {
    /// Whether all three are the same, for every question.
    pub matched: bool,
    /// Voters who voted.
    pub participations: u64,
    /// Ballots stored.
    pub ballots: u64,
    /// Ballots counted.
    pub counted: u64,
    /// When.
    pub at: DateTime<Utc>,
}

/// The figures of an election that has opened.
#[domain_model]
#[derive(Debug, Clone, PartialEq)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "independent facts, each a column of its own"
)]
pub struct Figures {
    /// Election id.
    pub election_id: Uuid,
    /// Tenant that owns the election.
    pub owner_tenant_id: Uuid,
    /// Election collection.
    pub collection_id: Option<Uuid>,
    /// Counts the changes of the row; a write names the revision it was made from.
    pub revision: i64,
    /// Where the election is.
    pub phase: Phase,
    /// Secret ballot: no tallies before the reconciliation.
    pub secret: bool,
    /// Voters may follow the tallies while voting.
    pub live: bool,
    /// Voters in the snapshot.
    pub eligible: u64,
    /// Voters needed for the quorum; 0 without one.
    pub quorum_votes: u64,
    /// Voters who voted, as counted from events, then as reconciled.
    pub participated: u64,
    /// Grows with every change of the figures; live updates carry it.
    pub seq: u64,
    /// The `seq` last published.
    pub published_seq: u64,
    /// When the figures last changed.
    pub updated_at: DateTime<Utc>,
    /// When voting ended.
    pub closed_at: Option<DateTime<Utc>>,
    /// The compared totals.
    pub reconciled: Option<Reconciled>,
    /// When the results were released.
    pub released_at: Option<DateTime<Utc>>,
    /// Voters up to this id were told about the release.
    pub announced_through: Option<Uuid>,
    /// Whether every voter was told.
    pub announced: bool,
    /// One per question, in the order of the ballot.
    pub tallies: Vec<Tally>,
}

/// What other gears and the screens hear about results (DESIGN §11.1).
#[domain_model]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Notice {
    /// New turnout.
    Turnout,
    /// New tallies, for staff.
    Tally,
    /// New tallies, for voters.
    PublicTally,
    /// The totals were compared.
    Reconciled,
    /// The results are released to a voter.
    ReleasedTo(Uuid),
}

/// A change of an election's figures, written in one transaction with its notices.
#[domain_model]
#[derive(Debug, Clone)]
pub struct Change {
    /// The figures after the change; `revision` is the one it was made from.
    pub figures: Figures,
    /// Whether this is the first time the election is seen.
    pub is_new: bool,
    /// The event it comes from: an event changes the figures once.
    pub event_id: Option<Uuid>,
    /// Ballots to add to an hour of the turnout history.
    pub history: Option<TurnoutHour>,
    /// Published once the change is committed.
    pub notices: Vec<Notice>,
}

impl Change {
    /// A change to `figures` without anything else.
    #[must_use]
    pub fn of(figures: Figures) -> Self {
        Self {
            figures,
            is_new: false,
            event_id: None,
            history: None,
            notices: Vec::new(),
        }
    }
}

/// Writes changes of figures.
#[async_trait]
pub trait Recorder: Send + Sync {
    /// Writes a change; `false` when its event was applied before.
    async fn record(&self, change: Change) -> Result<bool, StoreError>;
}

/// Elections the engine looks for.
#[domain_model]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Work {
    /// Open, with figures unchanged since the time.
    Quiet(DateTime<Utc>),
    /// Closed before the time and never compared.
    Reconcile(DateTime<Utc>),
    /// Compared, and the totals differ.
    Mismatched,
    /// Reconciled and not known to be released.
    AwaitRelease,
    /// Released, with voters who were not told.
    Announce,
    /// Figures that were not published.
    Publish,
}

/// Totals over the elections in scope.
#[domain_model]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Totals {
    /// Open elections.
    pub open: u64,
    /// Closed ones that are not released.
    pub closed: u64,
    /// Ballots cast in the open ones.
    pub ballots: u64,
}

/// Figures of elections.
#[async_trait]
pub trait ResultsStore: Recorder {
    /// The figures of an election.
    async fn find(&self, scope: &AccessScope, id: Uuid) -> Result<Option<Figures>, StoreError>;

    /// Up to `limit` figures in id order, after `after`, without their tallies.
    async fn page(
        &self,
        scope: &AccessScope,
        after: Option<Uuid>,
        limit: u64,
    ) -> Result<Vec<Figures>, StoreError>;

    /// The turnout history of an election, oldest hour first.
    async fn history(&self, figures: &Figures) -> Result<Vec<TurnoutHour>, StoreError>;

    /// Ballots accepted per day (UTC) since `since` in the elections in scope, oldest
    /// first; days without a ballot are left out.
    async fn ballots_per_day(
        &self,
        scope: &AccessScope,
        since: DateTime<Utc>,
    ) -> Result<Vec<(NaiveDate, u64)>, StoreError>;

    /// Totals for the overview.
    async fn totals(&self, scope: &AccessScope) -> Result<Totals, StoreError>;

    /// Up to `limit` elections of any tenant that need `work`, after the id `after`.
    async fn find_work(
        &self,
        work: Work,
        after: Option<Uuid>,
        limit: u64,
    ) -> Result<Vec<Uuid>, StoreError>;

    /// Forgets the events applied before `before`: the broker no longer repeats them.
    async fn forget_events(&self, before: DateTime<Utc>) -> Result<(), StoreError>;
}

/// What the results of an election depend on, as its caller may see it.
#[domain_model]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Visible {
    /// Lifecycle state.
    pub status: ElectionStatus,
    /// Who sees the results when.
    pub visibility: ResultsVisibility,
    /// Open or secret ballot.
    pub secrecy: Secrecy,
}

/// Election Manager. The first three methods use the gear's own identity.
#[async_trait]
pub trait Elections: Send + Sync {
    /// The election; none when it does not exist.
    async fn get(&self, id: Uuid) -> Result<Option<Election>, CanonicalError>;

    /// The elections that are open or closed and not released.
    async fn active(&self) -> Result<Vec<(Uuid, ElectionStatus)>, CanonicalError>;

    /// Voters of the snapshot in id order, after `after`; empty at the end.
    async fn voters(&self, id: Uuid, after: Option<Uuid>) -> Result<Vec<Uuid>, CanonicalError>;

    /// The election as the caller may see it: as its voter, else as staff.
    async fn visible(&self, ctx: &SecurityContext, id: Uuid) -> Result<Visible, CanonicalError>;

    /// How many elections of the caller are scheduled.
    async fn scheduled(&self, ctx: &SecurityContext) -> Result<u64, CanonicalError>;
}

/// The stored ballots, read with the gear's own identity.
#[async_trait]
pub trait Ballots: Send + Sync {
    /// How many there are.
    async fn counts(&self, election_id: Uuid) -> Result<BallotCounts, CanonicalError>;

    /// The choices of one page of ballots and the cursor of the next page.
    async fn page(
        &self,
        election_id: Uuid,
        cursor: Option<String>,
    ) -> Result<(Vec<Vec<Choice>>, Option<String>), CanonicalError>;
}

/// The voting method plugins. An error names the rule, never the choice.
pub trait Methods: Send + Sync {
    /// Counts choices of a question.
    ///
    /// # Errors
    /// No plugin serves the method, or it refuses a choice.
    fn count(
        &self,
        method_type: &str,
        config: &Value,
        options: &[Uuid],
        choices: &[Value],
    ) -> Result<Value, String>;

    /// Adds two results.
    ///
    /// # Errors
    /// No plugin serves the method, or it does not know the results.
    fn merge(&self, method_type: &str, left: &Value, right: &Value) -> Result<Value, String>;
}
