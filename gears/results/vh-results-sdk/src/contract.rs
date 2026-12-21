//! `ResultsApi`: the Results Engine contract.
//!
//! Every method takes the caller's `SecurityContext`; the implementation asks the PDP
//! before it reads or writes (docs/arch/authorization.md §4).

use toolkit_canonical_errors::CanonicalError;
use toolkit_security::SecurityContext;
use uuid::Uuid;

use crate::models::{ElectionResults, Export, LiveState, NewExport, Overview, Turnout};

/// Results Engine: turnout, tallies, reconciliation, release and exports (DESIGN §7.3).
#[toolkit::contract(gear = "results", version = "v1")]
pub trait ResultsApi: Send + Sync {
    /// Live figures with their event sequence. PEP: turnout `get`.
    ///
    /// # Errors
    /// `NotFound`, `PermissionDenied`, `Unimplemented`.
    #[idempotency(SafeRead)]
    async fn get_live_state(
        &self,
        ctx: SecurityContext,
        election_id: Uuid,
    ) -> Result<LiveState, CanonicalError>;

    /// Turnout. PEP: turnout `get`.
    ///
    /// # Errors
    /// `NotFound`, `PermissionDenied`, `Unimplemented`.
    #[idempotency(SafeRead)]
    async fn get_turnout(
        &self,
        ctx: SecurityContext,
        election_id: Uuid,
    ) -> Result<Turnout, CanonicalError>;

    /// Results. PEP: result `get` once released, `get_unreleased` before.
    ///
    /// # Errors
    /// `NotFound`, `FailedPrecondition` before closing, `PermissionDenied`,
    /// `Unimplemented`.
    #[idempotency(SafeRead)]
    async fn get_results(
        &self,
        ctx: SecurityContext,
        election_id: Uuid,
    ) -> Result<ElectionResults, CanonicalError>;

    /// Dashboard figures. PEP: overview `get`.
    ///
    /// # Errors
    /// `PermissionDenied`, `Unimplemented`.
    #[idempotency(SafeRead)]
    async fn get_overview(&self, ctx: SecurityContext) -> Result<Overview, CanonicalError>;

    /// Starts a results export. PEP: export `create`.
    ///
    /// # Errors
    /// `NotFound`, `FailedPrecondition` before reconciliation, `PermissionDenied`,
    /// `Unimplemented`.
    #[idempotency(NonIdempotentWrite)]
    async fn create_export(
        &self,
        ctx: SecurityContext,
        election_id: Uuid,
        export: NewExport,
    ) -> Result<Export, CanonicalError>;
}
