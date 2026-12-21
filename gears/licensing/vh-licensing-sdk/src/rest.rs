//! REST projection of [`LicensingApi`] under `/cf/licensing/v1` (DESIGN §12). Account
//! provisioning is `#[internal]`: Onboarding calls it, the edge does not expose it.

use toolkit_canonical_errors::CanonicalError;
use toolkit_security::SecurityContext;

use crate::contract::LicensingApi;
use crate::models::{Catalog, License, NewAccount, PlanChange};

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
}
