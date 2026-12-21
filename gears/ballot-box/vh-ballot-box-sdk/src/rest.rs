//! REST projection of [`BallotBoxApi`] under `/cf/ballot-box/v1` (DESIGN §12). The two
//! methods Results Engine calls are `#[internal]`: they are not exposed at the edge.

use toolkit_canonical_errors::CanonicalError;
use toolkit_security::SecurityContext;
use uuid::Uuid;

use crate::contract::BallotBoxApi;
use crate::models::{
    BallotCounts, BallotForm, BallotReceipt, NewBallot, PageQuery, ParticipationPage,
    SealedBallotPage,
};

/// HTTP projection of [`BallotBoxApi`].
#[toolkit::rest_contract(
    base_path = "/ballot-box/v1",
    visibility = "exposed",
    require_full_coverage
)]
pub trait BallotBoxApiRest: BallotBoxApi {
    #[get("/elections/{election_id}/ballot-form")]
    #[retryable]
    async fn get_ballot_form(
        &self,
        ctx: SecurityContext,
        election_id: Uuid,
    ) -> Result<BallotForm, CanonicalError>;

    #[post("/elections/{election_id}/ballots")]
    async fn cast_ballot(
        &self,
        ctx: SecurityContext,
        election_id: Uuid,
        ballot: NewBallot,
    ) -> Result<BallotReceipt, CanonicalError>;

    #[get("/me/participations")]
    #[retryable]
    async fn my_participations(
        &self,
        ctx: SecurityContext,
        query: PageQuery,
    ) -> Result<ParticipationPage, CanonicalError>;

    #[get("/elections/{election_id}/counts")]
    #[retryable]
    #[internal]
    async fn count_ballots(
        &self,
        ctx: SecurityContext,
        election_id: Uuid,
    ) -> Result<BallotCounts, CanonicalError>;

    #[get("/elections/{election_id}/sealed-ballots")]
    #[retryable]
    #[internal]
    async fn list_sealed_ballots(
        &self,
        ctx: SecurityContext,
        election_id: Uuid,
        query: PageQuery,
    ) -> Result<SealedBallotPage, CanonicalError>;
}
