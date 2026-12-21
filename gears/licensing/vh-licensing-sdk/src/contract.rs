//! `LicensingApi`: the Licensing contract.
//!
//! Every method takes the caller's `SecurityContext`; the implementation asks the PDP
//! before it reads or writes (docs/arch/authorization.md §4).

use toolkit_canonical_errors::CanonicalError;
use toolkit_security::SecurityContext;

use crate::models::{Catalog, License, NewAccount, PlanChange};

/// Licensing: the catalog and each account's plan (DESIGN §7.6).
#[toolkit::contract(gear = "licensing", version = "v1")]
pub trait LicensingApi: Send + Sync {
    /// The plan catalog. PEP: catalog `get`.
    ///
    /// # Errors
    /// `PermissionDenied`, `Unimplemented`.
    #[idempotency(SafeRead)]
    async fn get_catalog(&self, ctx: SecurityContext) -> Result<Catalog, CanonicalError>;

    /// The licence of the caller's account. PEP: license `get`.
    ///
    /// # Errors
    /// `PermissionDenied`, `Unimplemented`.
    #[idempotency(SafeRead)]
    async fn get_license(&self, ctx: SecurityContext) -> Result<License, CanonicalError>;

    /// Switches the caller's account to another plan; never blocked by usage
    /// (VH-LIC-008). PEP: license `update`.
    ///
    /// # Errors
    /// `PermissionDenied` (only the account's top-level admins), `Unimplemented`.
    #[idempotency(IdempotentWrite)]
    async fn change_plan(
        &self,
        ctx: SecurityContext,
        change: PlanChange,
    ) -> Result<License, CanonicalError>;

    /// Gives a new account the default plan, for Onboarding (internal). PEP: license
    /// `update` on the new account.
    ///
    /// # Errors
    /// `AlreadyExists`, `PermissionDenied`, `Unimplemented`.
    #[idempotency(IdempotentWrite)]
    async fn provision_account(
        &self,
        ctx: SecurityContext,
        account: NewAccount,
    ) -> Result<License, CanonicalError>;
}
