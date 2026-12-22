//! `ResultsApi`: the Results Engine contract.
//!
//! Every method takes the caller's `SecurityContext`; the implementation asks the PDP
//! before it reads or writes (docs/arch/authorization.md §4).

use toolkit_canonical_errors::CanonicalError;
use toolkit_security::SecurityContext;
use uuid::Uuid;

use crate::models::{
    ElectionResults, Export, LiveState, NewExport, Overview, PageQuery, Turnout, TurnoutPage,
};

/// Results Engine: turnout, tallies, reconciliation, release and exports (DESIGN §7.3).
#[toolkit::contract(gear = "results", version = "v1")]
pub trait ResultsApi: Send + Sync {
    /// Live figures with their event sequence. PEP: turnout `get`.
    ///
    /// # Errors
    /// `NotFound` before the opening, `PermissionDenied`.
    #[idempotency(SafeRead)]
    async fn get_live_state(
        &self,
        ctx: SecurityContext,
        election_id: Uuid,
    ) -> Result<LiveState, CanonicalError>;

    /// Turnout. PEP: turnout `get`.
    ///
    /// # Errors
    /// `NotFound` before the opening, `PermissionDenied`.
    #[idempotency(SafeRead)]
    async fn get_turnout(
        &self,
        ctx: SecurityContext,
        election_id: Uuid,
    ) -> Result<Turnout, CanonicalError>;

    /// Turnout of every election the caller may follow, in id order. PEP: turnout
    /// `get`.
    ///
    /// # Errors
    /// `InvalidArgument` for a bad cursor, `PermissionDenied`.
    #[idempotency(SafeRead)]
    async fn list_turnout(
        &self,
        ctx: SecurityContext,
        query: PageQuery,
    ) -> Result<TurnoutPage, CanonicalError>;

    /// Results. PEP: result `get_unreleased` for staff at any stage; `get` for voters
    /// and auditors once released, or while open when the visibility is `live`. Those
    /// must also be allowed to see the election.
    ///
    /// # Errors
    /// `NotFound` before the opening, `PermissionDenied`, also for a voter before the
    /// release.
    #[idempotency(SafeRead)]
    async fn get_results(
        &self,
        ctx: SecurityContext,
        election_id: Uuid,
    ) -> Result<ElectionResults, CanonicalError>;

    /// Dashboard figures. PEP: overview `get`.
    ///
    /// # Errors
    /// `PermissionDenied`.
    #[idempotency(SafeRead)]
    async fn get_overview(&self, ctx: SecurityContext) -> Result<Overview, CanonicalError>;

    /// The released results as a file: sums only (VH-RES-016). Nothing is stored. PEP:
    /// export `create`.
    ///
    /// # Errors
    /// `NotFound` before the opening, `FailedPrecondition` before the release,
    /// `PermissionDenied`.
    #[idempotency(NonIdempotentWrite)]
    async fn create_export(
        &self,
        ctx: SecurityContext,
        election_id: Uuid,
        export: NewExport,
    ) -> Result<Export, CanonicalError>;
}
