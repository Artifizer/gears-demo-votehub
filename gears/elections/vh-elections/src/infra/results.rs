//! [`Results`] on Results Engine's contract, in process or remote.

use std::sync::Arc;

use async_trait::async_trait;
use toolkit::client_hub::ClientHub;
use toolkit_canonical_errors::CanonicalError;
use toolkit_security::SecurityContext;
use uuid::Uuid;
use vh_results_sdk::ResultsApi;
use vh_results_sdk::models::{ElectionResults, ReconciliationStatus};

use crate::domain::ports::{Outcome, Results, Totals};

/// Results Engine, looked up at each call: it starts after this gear's `init`.
pub struct HubResults(pub Arc<ClientHub>);

#[async_trait]
impl Results for HubResults {
    async fn outcome(
        &self,
        ctx: &SecurityContext,
        election_id: Uuid,
    ) -> Result<Outcome, CanonicalError> {
        let api = self
            .0
            .get::<dyn ResultsApi>()
            .map_err(|_| CanonicalError::service_unavailable().create())?;
        match api.get_results(ctx.clone(), election_id).await {
            Ok(results) => Ok(outcome(&results)),
            // It has not heard of the election yet.
            Err(CanonicalError::NotFound { .. }) => Ok(Outcome::Pending),
            Err(err) => Err(err),
        }
    }
}

fn outcome(results: &ElectionResults) -> Outcome {
    match results.reconciliation.map(|totals| totals.status) {
        None | Some(ReconciliationStatus::Pending) => Outcome::Pending,
        Some(ReconciliationStatus::Mismatched) => Outcome::Mismatched,
        Some(ReconciliationStatus::Matched) => Outcome::Matched(Totals {
            accepted: results.turnout.participated,
            eligible: results.turnout.eligible,
            quorum_met: results.quorum_met,
        }),
    }
}
