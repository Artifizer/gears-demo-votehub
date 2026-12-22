//! REST projection of [`LicensingApi`] under `/cf/licensing/v1` (DESIGN §12). What
//! Onboarding and Election Manager call is `#[internal]`: the edge does not expose it.

use toolkit_canonical_errors::CanonicalError;
use toolkit_security::SecurityContext;
use uuid::Uuid;

use crate::contract::LicensingApi;
use crate::models::{ActiveElection, Catalog, License, NewAccount, PlanChange};

/// HTTP projection of [`LicensingApi`].
#[toolkit::rest_contract(
    base_path = "/licensing/v1",
    visibility = "exposed",
    require_full_coverage
)]
pub trait LicensingApiRest: LicensingApi {
    #[get("/catalog")]
    #[retryable]
    async fn get_catalog(&self, ctx: SecurityContext) -> Result<Catalog, CanonicalError>;

    #[get("/license")]
    #[retryable]
    async fn get_license(&self, ctx: SecurityContext) -> Result<License, CanonicalError>;

    #[put("/license")]
    async fn change_plan(
        &self,
        ctx: SecurityContext,
        change: PlanChange,
    ) -> Result<License, CanonicalError>;

    #[post("/accounts")]
    #[internal]
    async fn provision_account(
        &self,
        ctx: SecurityContext,
        account: NewAccount,
    ) -> Result<License, CanonicalError>;

    #[get("/tenants/{tenant_id}/license")]
    #[retryable]
    #[internal]
    async fn get_tenant_license(
        &self,
        ctx: SecurityContext,
        tenant_id: Uuid,
    ) -> Result<License, CanonicalError>;

    #[post("/active-elections")]
    #[internal]
    async fn allocate_active_election(
        &self,
        ctx: SecurityContext,
        election: ActiveElection,
    ) -> Result<License, CanonicalError>;

    #[delete("/active-elections/{election_id}")]
    #[internal]
    async fn return_active_election(
        &self,
        ctx: SecurityContext,
        election_id: Uuid,
    ) -> Result<(), CanonicalError>;
}
