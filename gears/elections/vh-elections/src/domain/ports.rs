//! What the domain needs from storage, the platform and the other gears.

use std::collections::BTreeSet;

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use serde_json::Value;
use toolkit_canonical_errors::CanonicalError;
use toolkit_macros::domain_model;
use toolkit_security::{AccessScope, SecurityContext};
use uuid::Uuid;
use vh_elections_sdk::models::{
    Election, ElectionPage, EligibleGroup, ListQuery, VoterElectionPage,
};
use vh_licensing_sdk::models::License;

/// Why the store could not answer.
#[domain_model]
#[derive(Debug)]
pub enum StoreError {
    /// The caller's list query is invalid.
    Query(CanonicalError),
    /// Events cannot be recorded yet: the broker is still starting.
    NotReady,
    /// The database or the outbox failed.
    Failed(String),
}

impl From<StoreError> for CanonicalError {
    fn from(err: StoreError) -> Self {
        match err {
            StoreError::Query(err) => err,
            StoreError::NotReady => Self::service_unavailable().create(),
            StoreError::Failed(err) => Self::internal(format!("election store: {err}")).create(),
        }
    }
}

/// An election as stored.
#[domain_model]
#[derive(Debug, Clone)]
pub struct Stored {
    /// The election.
    pub election: Election,
    /// Counts the changes; a write names the revision it was made from.
    pub revision: i64,
    /// Whether the election may hold a unit of the account's `active_elections`.
    pub unit_held: bool,
}

/// What other gears hear about an election (DESIGN §11.1).
#[domain_model]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Notice {
    /// Draft → scheduled.
    Scheduled,
    /// Scheduled → draft.
    Unscheduled,
    /// The snapshot is frozen and ballots are accepted.
    Opened,
    /// No more ballots.
    Closed,
    /// The results are open to the voters.
    Released(Totals),
    /// One eligible voter is invited to vote.
    Invited(Uuid),
}

/// Turnout of an election whose results are reconciled.
#[domain_model]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Totals {
    /// Ballots counted.
    pub accepted: u64,
    /// Voters in the snapshot.
    pub eligible: u64,
    /// Whether the quorum was reached.
    pub quorum_met: bool,
}

/// How far the counting of a closed election is.
#[domain_model]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// The ballots are not counted yet.
    Pending,
    /// Ballots and participations differ (VH-RES-012).
    Mismatched,
    /// Every ballot is counted.
    Matched(Totals),
}

/// A change of a stored election, written in one transaction with its notices.
#[domain_model]
#[derive(Debug, Clone)]
pub struct Change {
    /// The election after the change.
    pub election: Election,
    /// The revision the change was made from.
    pub revision: i64,
    /// See [`Stored::unit_held`].
    pub unit_held: bool,
    /// Whether questions and groups changed too.
    pub definition: bool,
    /// The eligible voters, when the change freezes them.
    pub snapshot: Option<BTreeSet<Uuid>>,
    /// Published once the change is committed.
    pub notices: Vec<Notice>,
    /// Key of the edit, when a product administrator makes the change.
    pub admin_edit: Option<Uuid>,
}

/// Elections the scheduler looks for.
#[domain_model]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Work {
    /// Scheduled, with `opens_at` reached.
    Open(DateTime<Utc>),
    /// Open, with `closes_at` reached.
    Close(DateTime<Utc>),
    /// Neither scheduled nor open, unchanged since the time, and maybe holding a unit.
    ReturnUnit(DateTime<Utc>),
    /// Scheduled or open.
    Active,
}

/// Elections and their snapshots.
#[async_trait]
pub trait ElectionStore: Send + Sync {
    /// Adds a draft.
    async fn insert(&self, scope: &AccessScope, election: &Election) -> Result<(), StoreError>;

    /// Reads one election.
    async fn find(&self, scope: &AccessScope, id: Uuid) -> Result<Option<Stored>, StoreError>;

    /// One page of the elections in scope.
    async fn list(
        &self,
        scope: &AccessScope,
        query: &ListQuery,
    ) -> Result<ElectionPage, StoreError>;

    /// One page of the elections in scope whose snapshot holds `voter`.
    async fn list_eligible(
        &self,
        scope: &AccessScope,
        voter: Uuid,
        query: &ListQuery,
    ) -> Result<VoterElectionPage, StoreError>;

    /// Writes a change; `false` when the election changed since `change.revision`.
    async fn save(&self, scope: &AccessScope, change: Change) -> Result<bool, StoreError>;

    /// Deletes a draft; `false` when it changed since `revision`.
    async fn delete(&self, scope: &AccessScope, stored: &Stored) -> Result<bool, StoreError>;

    /// Whether the snapshot of `election` holds `voter`.
    async fn is_eligible(&self, election: &Election, voter: Uuid) -> Result<bool, StoreError>;

    /// Up to `limit` voters of the snapshot, in id order, after `after`.
    async fn voters(
        &self,
        election: &Election,
        after: Option<Uuid>,
        limit: u64,
    ) -> Result<Vec<Uuid>, StoreError>;

    /// Up to `limit` elections of any tenant that need `work`, after the id `after`.
    async fn find_work(
        &self,
        work: Work,
        after: Option<Uuid>,
        limit: u64,
    ) -> Result<Vec<Uuid>, StoreError>;
}

/// Tenants, groups, roles and the licence, asked with the gear's own identity.
#[async_trait]
pub trait Platform: Send + Sync {
    /// Whether the user group exists in `tenant_id` or below it.
    async fn has_user_group(&self, tenant_id: Uuid, group_id: Uuid)
    -> Result<bool, CanonicalError>;

    /// Whether the election collection belongs to `tenant_id` or to a tenant above it in
    /// the organization.
    async fn has_collection(&self, tenant_id: Uuid, group_id: Uuid)
    -> Result<bool, CanonicalError>;

    /// The collection of elections that name none: *General* of the organization, made
    /// when it is first needed.
    async fn default_collection(&self, tenant_id: Uuid) -> Result<Uuid, CanonicalError>;

    /// Makes the election a member of the collection, unless it is one.
    async fn join_collection(
        &self,
        collection: Uuid,
        election_id: Uuid,
    ) -> Result<(), CanonicalError>;

    /// Takes the election out of the collection, if it is a member.
    async fn leave_collection(
        &self,
        collection: Uuid,
        election_id: Uuid,
    ) -> Result<(), CanonicalError>;

    /// The members of `groups` who hold `voter` in `tenant_id` (VH-AUD-007).
    async fn eligible_voters(
        &self,
        tenant_id: Uuid,
        groups: &[EligibleGroup],
    ) -> Result<BTreeSet<Uuid>, CanonicalError>;

    /// The licence of the tenant's account.
    async fn license(&self, tenant_id: Uuid) -> Result<License, CanonicalError>;

    /// Takes a unit of `active_elections` for the election, unless it holds one.
    async fn take_unit(
        &self,
        tenant_id: Uuid,
        election_id: Uuid,
    ) -> Result<License, CanonicalError>;

    /// Returns the election's unit, if it holds one.
    async fn return_unit(&self, election_id: Uuid) -> Result<(), CanonicalError>;
}

/// Results Engine.
#[async_trait]
pub trait Results: Send + Sync {
    /// The outcome of a closed election, asked in the name of the caller.
    async fn outcome(
        &self,
        ctx: &SecurityContext,
        election_id: Uuid,
    ) -> Result<Outcome, CanonicalError>;
}

/// The voting method plugins.
pub trait Methods: Send + Sync {
    /// Whether a plugin serves the method.
    fn known(&self, method_type: &str) -> bool;

    /// Checks a question's settings; the error says what is wrong.
    ///
    /// # Errors
    /// The method is unknown or refuses the settings.
    fn check(&self, method_type: &str, config: &Value, options: &[Uuid]) -> Result<(), String>;
}
