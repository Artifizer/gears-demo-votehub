//! [`Elections`] on Election Manager's contract, in process or remote.

use std::sync::Arc;

use async_trait::async_trait;
use toolkit::client_hub::ClientHub;
use toolkit_canonical_errors::CanonicalError;
use toolkit_security::SecurityContext;
use uuid::Uuid;
use vh_elections_sdk::ElectionsApi;
use vh_elections_sdk::models::{
    Election, ElectionStatus, ElectionSummary, EligibilityQuery, ListQuery,
};

use crate::domain::ports::{Elections, Visible};

/// Elections per page; Election Manager gives no more.
const PAGE: u64 = 100;
/// Voters per page.
const VOTERS: u64 = 1000;

/// Election Manager, looked up at each call: it starts after this gear's `init`.
pub struct HubElections {
    /// Where it is registered.
    pub hub: Arc<ClientHub>,
    /// The gear's own identity.
    pub identity: SecurityContext,
}

impl HubElections {
    fn api(&self) -> Result<Arc<dyn ElectionsApi>, CanonicalError> {
        self.hub
            .get::<dyn ElectionsApi>()
            .map_err(|_| CanonicalError::service_unavailable().create())
    }

    async fn all(
        &self,
        ctx: &SecurityContext,
        filter: &str,
    ) -> Result<Vec<ElectionSummary>, CanonicalError> {
        let api = self.api()?;
        let mut found = Vec::new();
        let mut cursor = None;
        loop {
            let first = cursor.is_none();
            let query = ListQuery {
                filter: Some(filter.to_owned()),
                orderby: first.then(|| "id asc".to_owned()),
                limit: Some(PAGE),
                cursor,
            };
            let page = api.list_elections(ctx.clone(), query).await?;
            found.extend(page.items);
            cursor = page.next_cursor;
            if cursor.is_none() {
                return Ok(found);
            }
        }
    }
}

#[async_trait]
impl Elections for HubElections {
    async fn get(&self, id: Uuid) -> Result<Option<Election>, CanonicalError> {
        match self.api()?.get_election(self.identity.clone(), id).await {
            Ok(election) => Ok(Some(election)),
            Err(CanonicalError::NotFound { .. }) => Ok(None),
            Err(err) => Err(err),
        }
    }

    async fn active(&self) -> Result<Vec<(Uuid, ElectionStatus)>, CanonicalError> {
        let found = self
            .all(&self.identity, "status eq 'open' or status eq 'closed'")
            .await?;
        Ok(found.into_iter().map(|e| (e.id, e.status)).collect())
    }

    async fn voters(&self, id: Uuid, after: Option<Uuid>) -> Result<Vec<Uuid>, CanonicalError> {
        let query = EligibilityQuery {
            members: Some(true),
            limit: Some(VOTERS),
            cursor: after.map(|voter| voter.to_string()),
        };
        let page = self
            .api()?
            .get_eligibility(self.identity.clone(), id, query)
            .await?;
        Ok(page.voters)
    }

    async fn visible(&self, ctx: &SecurityContext, id: Uuid) -> Result<Visible, CanonicalError> {
        let api = self.api()?;
        let refused = match api.get_for_voting(ctx.clone(), id).await {
            Ok(election) => {
                return Ok(Visible {
                    status: election.status,
                    visibility: election.results_visibility,
                    secrecy: election.secrecy,
                });
            }
            Err(
                err @ (CanonicalError::PermissionDenied { .. } | CanonicalError::NotFound { .. }),
            ) => err,
            Err(err) => return Err(err),
        };
        match api.get_election(ctx.clone(), id).await {
            Ok(election) => Ok(Visible {
                status: election.status,
                visibility: election.results_visibility,
                secrecy: election.secrecy,
            }),
            Err(CanonicalError::PermissionDenied { .. }) => Err(refused),
            Err(err) => Err(err),
        }
    }

    async fn scheduled(&self, ctx: &SecurityContext) -> Result<u64, CanonicalError> {
        let found = self.all(ctx, "status eq 'scheduled'").await?;
        Ok(found.len() as u64)
    }
}
