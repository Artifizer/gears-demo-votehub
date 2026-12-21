//! `ElectionsApi`: the Election Manager contract.
//!
//! The same trait serves in-process callers (`ClientHub`) and remote ones (the
//! generated REST client). Every method takes the caller's `SecurityContext`; the
//! implementation asks the PDP before it reads or writes (docs/arch/authorization.md
//! §4 lists the resource type and action of each method).

use toolkit_canonical_errors::CanonicalError;
use toolkit_security::SecurityContext;
use uuid::Uuid;

use crate::models::{
    Election, ElectionPage, ElectionPatch, Eligibility, EligibilityQuery, ListQuery, NewElection,
    SnapshotMembership, VoterElectionPage, VotingView,
};

/// Election Manager: definitions, lifecycle, eligibility snapshot (DESIGN §5, §7.1).
#[toolkit::contract(gear = "elections", version = "v1")]
pub trait ElectionsApi: Send + Sync {
    /// Creates a draft election. PEP: election `create`.
    ///
    /// # Errors
    /// `InvalidArgument` for an invalid definition, `PermissionDenied`, `Unimplemented`.
    #[idempotency(NonIdempotentWrite)]
    async fn create_election(
        &self,
        ctx: SecurityContext,
        election: NewElection,
    ) -> Result<Election, CanonicalError>;

    /// Lists the elections the caller may see. PEP: election `list`.
    ///
    /// # Errors
    /// `InvalidArgument` for an invalid query, `PermissionDenied`, `Unimplemented`.
    #[idempotency(SafeRead)]
    async fn list_elections(
        &self,
        ctx: SecurityContext,
        query: ListQuery,
    ) -> Result<ElectionPage, CanonicalError>;

    /// Reads one election. PEP: election `get`.
    ///
    /// # Errors
    /// `NotFound`, `PermissionDenied`, `Unimplemented`.
    #[idempotency(SafeRead)]
    async fn get_election(
        &self,
        ctx: SecurityContext,
        id: Uuid,
    ) -> Result<Election, CanonicalError>;

    /// Changes a draft. PEP: election `update`.
    ///
    /// # Errors
    /// `NotFound`, `FailedPrecondition` unless draft, `PermissionDenied`, `Unimplemented`.
    #[idempotency(IdempotentWrite)]
    async fn update_election(
        &self,
        ctx: SecurityContext,
        id: Uuid,
        patch: ElectionPatch,
    ) -> Result<Election, CanonicalError>;

    /// Deletes a draft. PEP: election `delete`.
    ///
    /// # Errors
    /// `NotFound`, `FailedPrecondition` unless draft, `PermissionDenied`, `Unimplemented`.
    #[idempotency(IdempotentWrite)]
    async fn delete_election(&self, ctx: SecurityContext, id: Uuid) -> Result<(), CanonicalError>;

    /// Draft → scheduled: validates, checks the licence (voter limit, active elections,
    /// secret ballots). PEP: election `schedule`.
    ///
    /// # Errors
    /// `FailedPrecondition`, `ResourceExhausted` (licence), `PermissionDenied`,
    /// `Unimplemented`.
    #[idempotency(IdempotentWrite)]
    async fn schedule_election(
        &self,
        ctx: SecurityContext,
        id: Uuid,
    ) -> Result<Election, CanonicalError>;

    /// Scheduled → draft; frees the active-election slot. PEP: election `unschedule`.
    ///
    /// # Errors
    /// `FailedPrecondition`, `PermissionDenied`, `Unimplemented`.
    #[idempotency(IdempotentWrite)]
    async fn unschedule_election(
        &self,
        ctx: SecurityContext,
        id: Uuid,
    ) -> Result<Election, CanonicalError>;

    /// Opens now and freezes the eligibility snapshot. PEP: election `open`.
    ///
    /// # Errors
    /// `FailedPrecondition`, `PermissionDenied`, `Unimplemented`.
    #[idempotency(IdempotentWrite)]
    async fn open_election(
        &self,
        ctx: SecurityContext,
        id: Uuid,
    ) -> Result<Election, CanonicalError>;

    /// Closes now. PEP: election `close`.
    ///
    /// # Errors
    /// `FailedPrecondition`, `PermissionDenied`, `Unimplemented`.
    #[idempotency(IdempotentWrite)]
    async fn close_election(
        &self,
        ctx: SecurityContext,
        id: Uuid,
    ) -> Result<Election, CanonicalError>;

    /// Releases reconciled results to voters. PEP: election `release`.
    ///
    /// # Errors
    /// `FailedPrecondition` before reconciliation, `PermissionDenied`, `Unimplemented`.
    #[idempotency(IdempotentWrite)]
    async fn release_election(
        &self,
        ctx: SecurityContext,
        id: Uuid,
    ) -> Result<Election, CanonicalError>;

    /// Eligible voter count, and the voters for managers. PEP: eligibility `get`, plus
    /// `list` when members are asked.
    ///
    /// # Errors
    /// `NotFound`, `PermissionDenied`, `Unimplemented`.
    #[idempotency(SafeRead)]
    async fn get_eligibility(
        &self,
        ctx: SecurityContext,
        id: Uuid,
        query: EligibilityQuery,
    ) -> Result<Eligibility, CanonicalError>;

    /// The caller's eligible elections (user panel). PEP: election `list_eligible`,
    /// joined with the snapshot.
    ///
    /// # Errors
    /// `PermissionDenied`, `Unimplemented`.
    #[idempotency(SafeRead)]
    async fn my_elections(
        &self,
        ctx: SecurityContext,
        query: ListQuery,
    ) -> Result<VoterElectionPage, CanonicalError>;

    /// The frozen definition of an open election, for Ballot Box (internal). PEP:
    /// election `get_eligible` under the voter's context.
    ///
    /// # Errors
    /// `NotFound`, `PermissionDenied`, `Unimplemented`.
    #[idempotency(SafeRead)]
    async fn get_for_voting(
        &self,
        ctx: SecurityContext,
        id: Uuid,
    ) -> Result<VotingView, CanonicalError>;

    /// Whether `user_id` is in the election's snapshot, for Ballot Box (internal). PEP:
    /// election `get_eligible`.
    ///
    /// # Errors
    /// `NotFound`, `PermissionDenied`, `Unimplemented`.
    #[idempotency(SafeRead)]
    async fn is_in_snapshot(
        &self,
        ctx: SecurityContext,
        id: Uuid,
        user_id: Uuid,
    ) -> Result<SnapshotMembership, CanonicalError>;
}
