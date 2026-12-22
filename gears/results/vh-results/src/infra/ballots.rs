//! [`Ballots`] on Ballot Box's contract, in process or remote.

use std::sync::Arc;

use async_trait::async_trait;
use toolkit::client_hub::ClientHub;
use toolkit_canonical_errors::CanonicalError;
use toolkit_security::SecurityContext;
use uuid::Uuid;
use vh_ballot_box_sdk::BallotBoxApi;
use vh_ballot_box_sdk::models::{BallotCounts, Choice, PageQuery};

use crate::domain::ports::Ballots;

/// Ballots read with one call.
const PAGE: u64 = 500;

/// Ballot Box, looked up at each call: it starts after this gear's `init`.
pub struct HubBallots {
    /// Where it is registered.
    pub hub: Arc<ClientHub>,
    /// The gear's own identity: nobody else may read stored ballots.
    pub identity: SecurityContext,
}

impl HubBallots {
    fn api(&self) -> Result<Arc<dyn BallotBoxApi>, CanonicalError> {
        self.hub
            .get::<dyn BallotBoxApi>()
            .map_err(|_| CanonicalError::service_unavailable().create())
    }
}

#[async_trait]
impl Ballots for HubBallots {
    async fn counts(&self, election_id: Uuid) -> Result<BallotCounts, CanonicalError> {
        self.api()?
            .count_ballots(self.identity.clone(), election_id)
            .await
    }

    async fn page(
        &self,
        election_id: Uuid,
        cursor: Option<String>,
    ) -> Result<(Vec<Vec<Choice>>, Option<String>), CanonicalError> {
        let query = PageQuery {
            limit: Some(PAGE),
            cursor,
        };
        let page = self
            .api()?
            .list_sealed_ballots(self.identity.clone(), election_id, query)
            .await?;
        // The voter of an open ballot is left behind here: counting does not need it.
        let choices = page.items.into_iter().map(|ballot| ballot.choices);
        Ok((choices.collect(), page.next_cursor))
    }
}
