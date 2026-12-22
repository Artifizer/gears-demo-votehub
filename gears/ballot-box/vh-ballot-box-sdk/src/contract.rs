//! `BallotBoxApi`: the Ballot Box contract.
//!
//! Every method takes the caller's `SecurityContext`; the implementation asks the PDP
//! before it reads or writes (docs/arch/authorization.md §4).

use toolkit_canonical_errors::CanonicalError;
use toolkit_security::SecurityContext;
use uuid::Uuid;

use crate::models::{
    BallotCounts, BallotForm, BallotReceipt, NewBallot, PageQuery, ParticipationPage,
    SealedBallotPage,
};

/// Ballot Box: ballot forms, casting, participation and sealed ballots (DESIGN §7.2).
#[toolkit::contract(gear = "ballot-box", version = "v1")]
pub trait BallotBoxApi: Send + Sync {
    /// The ballot form of an election the caller is eligible for, from its opening on,
    /// with the caller's participation. PEP: ballot form `get`.
    ///
    /// # Errors
    /// `NotFound` before the opening, `PermissionDenied`.
    #[idempotency(SafeRead)]
    async fn get_ballot_form(
        &self,
        ctx: SecurityContext,
        election_id: Uuid,
    ) -> Result<BallotForm, CanonicalError>;

    /// Casts the caller's ballot, once. PEP: ballot `cast`.
    ///
    /// # Errors
    /// `InvalidArgument` for a choice its method rejects, `AlreadyExists` for a second
    /// ballot, `FailedPrecondition` unless open, `ResourceExhausted` at the plan's voter
    /// limit, `NotFound`, `PermissionDenied`.
    #[idempotency(NonIdempotentWrite)]
    async fn cast_ballot(
        &self,
        ctx: SecurityContext,
        election_id: Uuid,
        ballot: NewBallot,
    ) -> Result<BallotReceipt, CanonicalError>;

    /// The caller's participations, latest first (user panel). PEP: participation `list`.
    ///
    /// # Errors
    /// `InvalidArgument` for a bad cursor, `PermissionDenied`.
    #[idempotency(SafeRead)]
    async fn my_participations(
        &self,
        ctx: SecurityContext,
        query: PageQuery,
    ) -> Result<ParticipationPage, CanonicalError>;

    /// Ballot counts of an election, for Results Engine (internal). PEP: sealed ballot
    /// `count`.
    ///
    /// # Errors
    /// `NotFound`, `PermissionDenied`.
    #[idempotency(SafeRead)]
    async fn count_ballots(
        &self,
        ctx: SecurityContext,
        election_id: Uuid,
    ) -> Result<BallotCounts, CanonicalError>;

    /// The ballots of an election in random order, for Results Engine (internal): open
    /// ballots at any time, secret ones once the election is closed. PEP: sealed ballot
    /// `list`.
    ///
    /// # Errors
    /// `NotFound`, `FailedPrecondition` for secret ballots before the end, `InvalidArgument` for a bad
    /// cursor, `PermissionDenied`.
    #[idempotency(SafeRead)]
    async fn list_sealed_ballots(
        &self,
        ctx: SecurityContext,
        election_id: Uuid,
        query: PageQuery,
    ) -> Result<SealedBallotPage, CanonicalError>;
}
