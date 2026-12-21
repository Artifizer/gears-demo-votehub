//! The Results Engine service.
//!
//! Every method first asks the PDP (docs/arch/authorization.md §4), then, in phase 5,
//! answers `Unimplemented`. Phase 7 adds the projections of DESIGN §7.3 (turnout and
//! tallies from `accepted` events, reconciliation with Ballot Box after closing,
//! release). Until results exist the stub cannot tell released from unreleased, so it
//! asks `get`; phase 7 asks `get_unreleased` before release.

use authz_resolver_sdk::{PolicyEnforcer, ResourceType};
use toolkit_canonical_errors::CanonicalError;
use toolkit_macros::domain_model;
use toolkit_security::SecurityContext;
use uuid::Uuid;
use vh_gear_support::pep::{ACCESS_DENIED, RESOURCE_PROPERTIES};
use vh_results_sdk::ResultResourceError;
use vh_results_sdk::gts::{EXPORT_TYPE, OVERVIEW_TYPE, RESULT_TYPE, TURNOUT_TYPE, actions};
use vh_results_sdk::models::{ElectionResults, Export, LiveState, NewExport, Overview, Turnout};

/// PEP descriptor of turnout and live state.
pub const TURNOUT: ResourceType = ResourceType::from_static(TURNOUT_TYPE, RESOURCE_PROPERTIES);
/// PEP descriptor of results.
pub const RESULT: ResourceType = ResourceType::from_static(RESULT_TYPE, RESOURCE_PROPERTIES);
/// PEP descriptor of the overview.
pub const OVERVIEW: ResourceType = ResourceType::from_static(OVERVIEW_TYPE, RESOURCE_PROPERTIES);
/// PEP descriptor of an export.
pub const EXPORT: ResourceType = ResourceType::from_static(EXPORT_TYPE, RESOURCE_PROPERTIES);

/// Results Engine operations behind [`vh_results_sdk::ResultsApi`].
#[domain_model]
pub struct ResultsService {
    enforcer: PolicyEnforcer,
}

impl ResultsService {
    /// A service that asks `enforcer` before every operation.
    #[must_use]
    pub fn new(enforcer: PolicyEnforcer) -> Self {
        Self { enforcer }
    }

    /// Authorizes, then answers that the operation is not implemented yet.
    async fn stub<T>(
        &self,
        ctx: &SecurityContext,
        resource: &ResourceType,
        action: &str,
        id: Option<Uuid>,
    ) -> Result<T, CanonicalError> {
        vh_gear_support::authorize(&self.enforcer, ctx, resource, action, id, || {
            ResultResourceError::permission_denied()
                .with_reason(ACCESS_DENIED)
                .create()
        })
        .await?;
        Err(ResultResourceError::unimplemented(format!(
            "{action} on {} is implemented in phase 7",
            resource.name()
        ))
        .create())
    }

    /// See [`vh_results_sdk::ResultsApi::get_live_state`].
    ///
    /// # Errors
    /// `PermissionDenied`; `Unimplemented` until phase 7.
    pub async fn live_state(
        &self,
        ctx: &SecurityContext,
        election_id: Uuid,
    ) -> Result<LiveState, CanonicalError> {
        self.stub(ctx, &TURNOUT, actions::GET, Some(election_id))
            .await
    }

    /// See [`vh_results_sdk::ResultsApi::get_turnout`].
    ///
    /// # Errors
    /// `PermissionDenied`; `Unimplemented` until phase 7.
    pub async fn turnout(
        &self,
        ctx: &SecurityContext,
        election_id: Uuid,
    ) -> Result<Turnout, CanonicalError> {
        self.stub(ctx, &TURNOUT, actions::GET, Some(election_id))
            .await
    }

    /// See [`vh_results_sdk::ResultsApi::get_results`].
    ///
    /// # Errors
    /// `PermissionDenied`; `Unimplemented` until phase 7.
    pub async fn results(
        &self,
        ctx: &SecurityContext,
        election_id: Uuid,
    ) -> Result<ElectionResults, CanonicalError> {
        self.stub(ctx, &RESULT, actions::GET, Some(election_id))
            .await
    }

    /// See [`vh_results_sdk::ResultsApi::get_overview`].
    ///
    /// # Errors
    /// `PermissionDenied`; `Unimplemented` until phase 7.
    pub async fn overview(&self, ctx: &SecurityContext) -> Result<Overview, CanonicalError> {
        self.stub(ctx, &OVERVIEW, actions::GET, None).await
    }

    /// See [`vh_results_sdk::ResultsApi::create_export`].
    ///
    /// # Errors
    /// `PermissionDenied`; `Unimplemented` until phase 7.
    pub async fn export(
        &self,
        ctx: &SecurityContext,
        election_id: Uuid,
        _export: NewExport,
    ) -> Result<Export, CanonicalError> {
        self.stub(ctx, &EXPORT, actions::CREATE, Some(election_id))
            .await
    }
}

#[cfg(test)]
#[path = "service_tests.rs"]
mod service_tests;
