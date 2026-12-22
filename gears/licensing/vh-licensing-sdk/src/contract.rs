//! `LicensingApi`: the Licensing contract.
//!
//! Every method takes the caller's `SecurityContext`; the implementation asks the PDP
//! before it reads or writes (docs/arch/authorization.md §4).

use toolkit_canonical_errors::CanonicalError;
use toolkit_security::SecurityContext;
use uuid::Uuid;

use crate::models::{ActiveElection, Catalog, License, NewAccount, PlanChange};

/// Licensing: the catalog and each account's plan (DESIGN §7.6).
#[toolkit::contract(gear = "licensing", version = "v1")]
pub trait LicensingApi: Send + Sync {
    /// The plan catalog. PEP: catalog `get`.
    ///
    /// # Errors
    /// `PermissionDenied`.
    #[idempotency(SafeRead)]
    async fn get_catalog(&self, ctx: SecurityContext) -> Result<Catalog, CanonicalError>;

    /// The licence of the caller's account. PEP: license `get`.
    ///
    /// # Errors
    /// `PermissionDenied`.
    #[idempotency(SafeRead)]
    async fn get_license(&self, ctx: SecurityContext) -> Result<License, CanonicalError>;

    /// Switches the caller's account to another plan; never blocked by usage
    /// (VH-LIC-008). PEP: license `update`.
    ///
    /// # Errors
    /// `PermissionDenied` (only the account's top-level admins).
    #[idempotency(IdempotentWrite)]
    async fn change_plan(
        &self,
        ctx: SecurityContext,
        change: PlanChange,
    ) -> Result<License, CanonicalError>;

    /// Gives a new account the default plan, for Onboarding (internal). An account that
    /// holds a plan keeps it. PEP: license `update` on the new account.
    ///
    /// # Errors
    /// `PermissionDenied`.
    #[idempotency(IdempotentWrite)]
    async fn provision_account(
        &self,
        ctx: SecurityContext,
        account: NewAccount,
    ) -> Result<License, CanonicalError>;

    /// The licence of the account that `tenant_id` belongs to, for Election Manager
    /// (internal). PEP: license `get` in the tenant.
    ///
    /// # Errors
    /// `PermissionDenied`.
    #[idempotency(SafeRead)]
    async fn get_tenant_license(
        &self,
        ctx: SecurityContext,
        tenant_id: Uuid,
    ) -> Result<License, CanonicalError>;

    /// Takes one unit of `active_elections` for an election that is about to be scheduled
    /// or opened, and answers the licence it was taken from (internal, VH-LIC-004).
    /// Again for the same election: nothing changes. PEP: license `allocate`.
    ///
    /// # Errors
    /// `ResourceExhausted` at the limit, `PermissionDenied`.
    #[idempotency(IdempotentWrite)]
    async fn allocate_active_election(
        &self,
        ctx: SecurityContext,
        election: ActiveElection,
    ) -> Result<License, CanonicalError>;

    /// Returns the unit of an election that closed or went back to draft (internal);
    /// nothing happens when it holds none. PEP: license `allocate`.
    ///
    /// # Errors
    /// `PermissionDenied`.
    #[idempotency(IdempotentWrite)]
    async fn return_active_election(
        &self,
        ctx: SecurityContext,
        election_id: Uuid,
    ) -> Result<(), CanonicalError>;
}
