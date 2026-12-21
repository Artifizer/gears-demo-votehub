//! REST projection of [`ElectionsApi`] under `/cf/elections/v1` (DESIGN §12).
//!
//! Lifecycle actions are custom methods (`POST /elections/{id}:open`). The router of
//! the linked axum cannot mix a path parameter with literal text in one segment
//! (gears-rust#4463, the same limitation Event Broker works around for `:seek`), so
//! those five are `#[server_manual]`: the gear serves them on one `POST
//! /elections/{id}` route that splits the suffix, and the generated client still calls
//! `…/{id}:open`. The two methods Ballot Box calls are `#[internal]`: they are not
//! exposed at the edge.

use toolkit_canonical_errors::CanonicalError;
use toolkit_security::SecurityContext;
use uuid::Uuid;

use crate::contract::ElectionsApi;
use crate::models::{
    Election, ElectionPage, ElectionPatch, Eligibility, EligibilityQuery, ListQuery, NewElection,
    SnapshotMembership, VoterElectionPage, VotingView,
};

/// HTTP projection of [`ElectionsApi`].
#[toolkit::rest_contract(
    base_path = "/elections/v1",
    visibility = "exposed",
    require_full_coverage
)]
pub trait ElectionsApiRest: ElectionsApi {
    #[post("/elections")]
    async fn create_election(
        &self,
        ctx: SecurityContext,
        election: NewElection,
    ) -> Result<Election, CanonicalError>;

    #[get("/elections")]
    #[retryable]
    async fn list_elections(
        &self,
        ctx: SecurityContext,
        query: ListQuery,
    ) -> Result<ElectionPage, CanonicalError>;

    #[get("/elections/{id}")]
    #[retryable]
    async fn get_election(
        &self,
        ctx: SecurityContext,
        id: Uuid,
    ) -> Result<Election, CanonicalError>;

    #[patch("/elections/{id}")]
    async fn update_election(
        &self,
        ctx: SecurityContext,
        id: Uuid,
        patch: ElectionPatch,
    ) -> Result<Election, CanonicalError>;

    #[delete("/elections/{id}")]
    async fn delete_election(&self, ctx: SecurityContext, id: Uuid) -> Result<(), CanonicalError>;

    #[post("/elections/{id}:schedule")]
    #[server_manual]
    async fn schedule_election(
        &self,
        ctx: SecurityContext,
        id: Uuid,
    ) -> Result<Election, CanonicalError>;

    #[post("/elections/{id}:unschedule")]
    #[server_manual]
    async fn unschedule_election(
        &self,
        ctx: SecurityContext,
        id: Uuid,
    ) -> Result<Election, CanonicalError>;

    #[post("/elections/{id}:open")]
    #[server_manual]
    async fn open_election(
        &self,
        ctx: SecurityContext,
        id: Uuid,
    ) -> Result<Election, CanonicalError>;

    #[post("/elections/{id}:close")]
    #[server_manual]
    async fn close_election(
        &self,
        ctx: SecurityContext,
        id: Uuid,
    ) -> Result<Election, CanonicalError>;

    #[post("/elections/{id}:release")]
    #[server_manual]
    async fn release_election(
        &self,
        ctx: SecurityContext,
        id: Uuid,
    ) -> Result<Election, CanonicalError>;

    #[get("/elections/{id}/eligibility")]
    #[retryable]
    async fn get_eligibility(
        &self,
        ctx: SecurityContext,
        id: Uuid,
        query: EligibilityQuery,
    ) -> Result<Eligibility, CanonicalError>;

    #[get("/me/elections")]
    #[retryable]
    async fn my_elections(
        &self,
        ctx: SecurityContext,
        query: ListQuery,
    ) -> Result<VoterElectionPage, CanonicalError>;

    #[get("/elections/{id}/voting-view")]
    #[retryable]
    #[internal]
    async fn get_for_voting(
        &self,
        ctx: SecurityContext,
        id: Uuid,
    ) -> Result<VotingView, CanonicalError>;

    #[get("/elections/{id}/snapshot/{user_id}")]
    #[retryable]
    #[internal]
    async fn is_in_snapshot(
        &self,
        ctx: SecurityContext,
        id: Uuid,
        user_id: Uuid,
    ) -> Result<SnapshotMembership, CanonicalError>;
}
