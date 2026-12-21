//! [`Elections`] on Election Manager's contract, in process or remote.

use std::sync::Arc;

use async_trait::async_trait;
use toolkit::client_hub::ClientHub;
use toolkit_canonical_errors::CanonicalError;
use toolkit_security::SecurityContext;
use uuid::Uuid;
use vh_elections_sdk::ElectionsApi;
use vh_elections_sdk::models::{Election, VotingView};

use crate::domain::ports::Elections;

/// Election Manager, looked up at each call: it starts after this gear's `init`.
pub struct HubElections(pub Arc<ClientHub>);

impl HubElections {
    fn api(&self) -> Result<Arc<dyn ElectionsApi>, CanonicalError> {
        self.0
            .get::<dyn ElectionsApi>()
            .map_err(|_| CanonicalError::service_unavailable().create())
    }
}

#[async_trait]
impl Elections for HubElections {
    async fn for_voting(
        &self,
        ctx: &SecurityContext,
        election_id: Uuid,
    ) -> Result<VotingView, CanonicalError> {
        self.api()?.get_for_voting(ctx.clone(), election_id).await
    }

    async fn get(
        &self,
        ctx: &SecurityContext,
        election_id: Uuid,
    ) -> Result<Election, CanonicalError> {
        self.api()?.get_election(ctx.clone(), election_id).await
    }
}
