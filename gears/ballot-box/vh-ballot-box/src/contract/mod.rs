//! The in-process implementation of [`BallotBoxApi`].

use std::sync::Arc;

use async_trait::async_trait;
use toolkit_canonical_errors::CanonicalError;
use toolkit_security::SecurityContext;
use uuid::Uuid;
use vh_ballot_box_sdk::BallotBoxApi;
use vh_ballot_box_sdk::models::{
    BallotCounts, BallotForm, BallotReceipt, NewBallot, PageQuery, ParticipationPage,
    SealedBallotPage,
};

use crate::domain::BallotService;

/// [`BallotBoxApi`] over the domain service, with no serialization.
pub struct BallotBoxLocalClient {
    service: Arc<BallotService>,
}

impl BallotBoxLocalClient {
    /// A client of `service`.
    #[must_use]
    pub fn new(service: Arc<BallotService>) -> Self {
        Self { service }
    }
}

#[async_trait]
impl BallotBoxApi for BallotBoxLocalClient {
    async fn get_ballot_form(
        &self,
        ctx: SecurityContext,
        election_id: Uuid,
    ) -> Result<BallotForm, CanonicalError> {
        self.service.form(&ctx, election_id).await
    }

    async fn cast_ballot(
        &self,
        ctx: SecurityContext,
        election_id: Uuid,
        ballot: NewBallot,
    ) -> Result<BallotReceipt, CanonicalError> {
        self.service.cast(&ctx, election_id, ballot).await
    }

    async fn my_participations(
        &self,
        ctx: SecurityContext,
        query: PageQuery,
    ) -> Result<ParticipationPage, CanonicalError> {
        self.service.participations(&ctx, query).await
    }

    async fn count_ballots(
        &self,
        ctx: SecurityContext,
        election_id: Uuid,
    ) -> Result<BallotCounts, CanonicalError> {
        self.service.counts(&ctx, election_id).await
    }

    async fn list_sealed_ballots(
        &self,
        ctx: SecurityContext,
        election_id: Uuid,
        query: PageQuery,
    ) -> Result<SealedBallotPage, CanonicalError> {
        self.service.sealed(&ctx, election_id, query).await
    }
}
