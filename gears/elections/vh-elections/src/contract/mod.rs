//! The in-process implementation of [`ElectionsApi`]: the client other gears get from
//! the `ClientHub` when Election Manager runs in their process.

use std::sync::Arc;

use async_trait::async_trait;
use toolkit_canonical_errors::CanonicalError;
use toolkit_security::SecurityContext;
use uuid::Uuid;
use vh_elections_sdk::ElectionsApi;
use vh_elections_sdk::gts::actions;
use vh_elections_sdk::models::{
    Election, ElectionPage, ElectionPatch, Eligibility, EligibilityQuery, ListQuery, NewElection,
    SnapshotMembership, VoterElectionPage, VotingView,
};

use crate::domain::ElectionService;

/// [`ElectionsApi`] over the domain service, with no serialization.
pub struct ElectionsLocalClient {
    service: Arc<ElectionService>,
}

impl ElectionsLocalClient {
    /// A client of `service`.
    #[must_use]
    pub fn new(service: Arc<ElectionService>) -> Self {
        Self { service }
    }
}

#[async_trait]
impl ElectionsApi for ElectionsLocalClient {
    async fn create_election(
        &self,
        ctx: SecurityContext,
        election: NewElection,
    ) -> Result<Election, CanonicalError> {
        self.service.create(&ctx, election).await
    }

    async fn list_elections(
        &self,
        ctx: SecurityContext,
        query: ListQuery,
    ) -> Result<ElectionPage, CanonicalError> {
        self.service.list(&ctx, query).await
    }

    async fn get_election(
        &self,
        ctx: SecurityContext,
        id: Uuid,
    ) -> Result<Election, CanonicalError> {
        self.service.get(&ctx, id).await
    }

    async fn update_election(
        &self,
        ctx: SecurityContext,
        id: Uuid,
        patch: ElectionPatch,
    ) -> Result<Election, CanonicalError> {
        self.service.update(&ctx, id, patch).await
    }

    async fn delete_election(&self, ctx: SecurityContext, id: Uuid) -> Result<(), CanonicalError> {
        self.service.delete(&ctx, id).await
    }

    async fn schedule_election(
        &self,
        ctx: SecurityContext,
        id: Uuid,
    ) -> Result<Election, CanonicalError> {
        self.service.transition(&ctx, id, actions::SCHEDULE).await
    }

    async fn unschedule_election(
        &self,
        ctx: SecurityContext,
        id: Uuid,
    ) -> Result<Election, CanonicalError> {
        self.service.transition(&ctx, id, actions::UNSCHEDULE).await
    }

    async fn open_election(
        &self,
        ctx: SecurityContext,
        id: Uuid,
    ) -> Result<Election, CanonicalError> {
        self.service.transition(&ctx, id, actions::OPEN).await
    }

    async fn close_election(
        &self,
        ctx: SecurityContext,
        id: Uuid,
    ) -> Result<Election, CanonicalError> {
        self.service.transition(&ctx, id, actions::CLOSE).await
    }

    async fn release_election(
        &self,
        ctx: SecurityContext,
        id: Uuid,
    ) -> Result<Election, CanonicalError> {
        self.service.transition(&ctx, id, actions::RELEASE).await
    }

    async fn get_eligibility(
        &self,
        ctx: SecurityContext,
        id: Uuid,
        query: EligibilityQuery,
    ) -> Result<Eligibility, CanonicalError> {
        self.service.eligibility(&ctx, id, query).await
    }

    async fn my_elections(
        &self,
        ctx: SecurityContext,
        query: ListQuery,
    ) -> Result<VoterElectionPage, CanonicalError> {
        self.service.mine(&ctx, query).await
    }

    async fn get_for_voting(
        &self,
        ctx: SecurityContext,
        id: Uuid,
    ) -> Result<VotingView, CanonicalError> {
        self.service.for_voting(&ctx, id).await
    }

    async fn is_in_snapshot(
        &self,
        ctx: SecurityContext,
        id: Uuid,
        user_id: Uuid,
    ) -> Result<SnapshotMembership, CanonicalError> {
        self.service.in_snapshot(&ctx, id, user_id).await
    }
}
