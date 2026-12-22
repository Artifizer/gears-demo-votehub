//! REST projection of [`ResultsApi`] under `/cf/results/v1` (DESIGN §12).

use toolkit_canonical_errors::CanonicalError;
use toolkit_security::SecurityContext;
use uuid::Uuid;

use crate::contract::ResultsApi;
use crate::models::{
    ElectionResults, Export, LiveState, NewExport, Overview, PageQuery, Turnout, TurnoutPage,
};

/// HTTP projection of [`ResultsApi`].
#[toolkit::rest_contract(
    base_path = "/results/v1",
    visibility = "exposed",
    require_full_coverage
)]
pub trait ResultsApiRest: ResultsApi {
    #[get("/elections/{election_id}/live-state")]
    #[retryable]
    async fn get_live_state(
        &self,
        ctx: SecurityContext,
        election_id: Uuid,
    ) -> Result<LiveState, CanonicalError>;

    #[get("/elections/{election_id}/turnout")]
    #[retryable]
    async fn get_turnout(
        &self,
        ctx: SecurityContext,
        election_id: Uuid,
    ) -> Result<Turnout, CanonicalError>;

    #[get("/turnout")]
    #[retryable]
    async fn list_turnout(
        &self,
        ctx: SecurityContext,
        query: PageQuery,
    ) -> Result<TurnoutPage, CanonicalError>;

    #[get("/elections/{election_id}/results")]
    #[retryable]
    async fn get_results(
        &self,
        ctx: SecurityContext,
        election_id: Uuid,
    ) -> Result<ElectionResults, CanonicalError>;

    #[get("/overview")]
    #[retryable]
    async fn get_overview(&self, ctx: SecurityContext) -> Result<Overview, CanonicalError>;

    #[post("/elections/{election_id}/exports")]
    async fn create_export(
        &self,
        ctx: SecurityContext,
        election_id: Uuid,
        export: NewExport,
    ) -> Result<Export, CanonicalError>;
}
