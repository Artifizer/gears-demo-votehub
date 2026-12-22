//! The in-process implementation of [`ResultsApi`].

use std::sync::Arc;

use async_trait::async_trait;
use toolkit_canonical_errors::CanonicalError;
use toolkit_security::SecurityContext;
use uuid::Uuid;
use vh_results_sdk::ResultsApi;
use vh_results_sdk::models::{
    ElectionResults, Export, LiveState, NewExport, Overview, PageQuery, Turnout, TurnoutPage,
};

use crate::domain::ResultsService;

/// [`ResultsApi`] over the domain service, with no serialization.
pub struct ResultsLocalClient {
    service: Arc<ResultsService>,
}

impl ResultsLocalClient {
    /// A client of `service`.
    #[must_use]
    pub fn new(service: Arc<ResultsService>) -> Self {
        Self { service }
    }
}

#[async_trait]
impl ResultsApi for ResultsLocalClient {
    async fn get_live_state(
        &self,
        ctx: SecurityContext,
        election_id: Uuid,
    ) -> Result<LiveState, CanonicalError> {
        self.service.live_state(&ctx, election_id).await
    }

    async fn get_turnout(
        &self,
        ctx: SecurityContext,
        election_id: Uuid,
    ) -> Result<Turnout, CanonicalError> {
        self.service.turnout(&ctx, election_id).await
    }

    async fn list_turnout(
        &self,
        ctx: SecurityContext,
        query: PageQuery,
    ) -> Result<TurnoutPage, CanonicalError> {
        self.service.turnouts(&ctx, query).await
    }

    async fn get_results(
        &self,
        ctx: SecurityContext,
        election_id: Uuid,
    ) -> Result<ElectionResults, CanonicalError> {
        self.service.results(&ctx, election_id).await
    }

    async fn get_overview(&self, ctx: SecurityContext) -> Result<Overview, CanonicalError> {
        self.service.overview(&ctx).await
    }

    async fn create_export(
        &self,
        ctx: SecurityContext,
        election_id: Uuid,
        export: NewExport,
    ) -> Result<Export, CanonicalError> {
        self.service.export(&ctx, election_id, export).await
    }
}
