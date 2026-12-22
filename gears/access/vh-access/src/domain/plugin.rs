//! The decision point as an `AuthZ` Resolver plugin.

use std::sync::Arc;

use async_trait::async_trait;
use authz_resolver_sdk::plugin_api::{BatchConcurrency, evaluate_batch_concurrently};
use authz_resolver_sdk::{
    AuthZResolverError, AuthZResolverPluginClient, EvaluationBatchRequest, EvaluationRequest,
    EvaluationResponse,
};
use toolkit_macros::domain_model;

use super::DecisionPoint;

/// [`AuthZResolverPluginClient`] over the decision point.
#[domain_model]
pub struct AccessPlugin {
    decisions: Arc<DecisionPoint>,
    limits: BatchConcurrency,
}

impl AccessPlugin {
    /// A plugin answering from `decisions`.
    #[must_use]
    pub fn new(decisions: Arc<DecisionPoint>, limits: BatchConcurrency) -> Self {
        Self { decisions, limits }
    }
}

#[async_trait]
impl AuthZResolverPluginClient for AccessPlugin {
    async fn evaluate(
        &self,
        request: EvaluationRequest,
    ) -> Result<EvaluationResponse, AuthZResolverError> {
        self.decisions.evaluate(&request).await
    }

    async fn evaluate_batch(
        &self,
        batch: &EvaluationBatchRequest,
    ) -> Result<Vec<EvaluationResponse>, AuthZResolverError> {
        evaluate_batch_concurrently(batch, &self.limits, |request| async move {
            self.decisions.evaluate(&request).await
        })
        .await
    }
}
