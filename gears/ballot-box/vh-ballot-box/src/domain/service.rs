//! The Ballot Box service.
//!
//! Every method first asks the PDP (docs/arch/authorization.md §4), then, in phase 5,
//! answers `Unimplemented`. Phase 7 adds the checks of DESIGN §7.2 (open window,
//! snapshot membership, one ballot per voter, method validation) and stores
//! participation and choices apart for secret ballots (ADR-0006). Choices are never
//! logged.

use authz_resolver_sdk::{PolicyEnforcer, ResourceType};
use toolkit_canonical_errors::CanonicalError;
use toolkit_macros::domain_model;
use toolkit_security::SecurityContext;
use uuid::Uuid;
use vh_ballot_box_sdk::BallotResourceError;
use vh_ballot_box_sdk::gts::{
    BALLOT_FORM_TYPE, BALLOT_TYPE, PARTICIPATION_TYPE, SEALED_BALLOT_TYPE, actions,
};
use vh_ballot_box_sdk::models::{
    BallotCounts, BallotForm, BallotReceipt, NewBallot, PageQuery, ParticipationPage,
    SealedBallotPage,
};
use vh_gear_support::pep::{ACCESS_DENIED, RESOURCE_PROPERTIES};

/// PEP descriptor of a ballot.
pub const BALLOT: ResourceType = ResourceType::from_static(BALLOT_TYPE, RESOURCE_PROPERTIES);
/// PEP descriptor of a ballot form.
pub const BALLOT_FORM: ResourceType =
    ResourceType::from_static(BALLOT_FORM_TYPE, RESOURCE_PROPERTIES);
/// PEP descriptor of a participation record.
pub const PARTICIPATION: ResourceType =
    ResourceType::from_static(PARTICIPATION_TYPE, RESOURCE_PROPERTIES);
/// PEP descriptor of sealed ballots.
pub const SEALED_BALLOT: ResourceType =
    ResourceType::from_static(SEALED_BALLOT_TYPE, RESOURCE_PROPERTIES);

/// Ballot Box operations behind [`vh_ballot_box_sdk::BallotBoxApi`].
#[domain_model]
pub struct BallotService {
    enforcer: PolicyEnforcer,
}

impl BallotService {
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
            BallotResourceError::permission_denied()
                .with_reason(ACCESS_DENIED)
                .create()
        })
        .await?;
        Err(BallotResourceError::unimplemented(format!(
            "{action} on {} is implemented in phase 7",
            resource.name()
        ))
        .create())
    }

    /// See [`vh_ballot_box_sdk::BallotBoxApi::get_ballot_form`].
    ///
    /// # Errors
    /// `PermissionDenied`; `Unimplemented` until phase 7.
    pub async fn form(
        &self,
        ctx: &SecurityContext,
        election_id: Uuid,
    ) -> Result<BallotForm, CanonicalError> {
        self.stub(ctx, &BALLOT_FORM, actions::GET, Some(election_id))
            .await
    }

    /// See [`vh_ballot_box_sdk::BallotBoxApi::cast_ballot`].
    ///
    /// # Errors
    /// `PermissionDenied`; `Unimplemented` until phase 7.
    pub async fn cast(
        &self,
        ctx: &SecurityContext,
        election_id: Uuid,
        _ballot: NewBallot,
    ) -> Result<BallotReceipt, CanonicalError> {
        self.stub(ctx, &BALLOT, actions::CAST, Some(election_id))
            .await
    }

    /// See [`vh_ballot_box_sdk::BallotBoxApi::my_participations`].
    ///
    /// # Errors
    /// `PermissionDenied`; `Unimplemented` until phase 7.
    pub async fn participations(
        &self,
        ctx: &SecurityContext,
        _query: PageQuery,
    ) -> Result<ParticipationPage, CanonicalError> {
        self.stub(ctx, &PARTICIPATION, actions::LIST, None).await
    }

    /// See [`vh_ballot_box_sdk::BallotBoxApi::count_ballots`].
    ///
    /// # Errors
    /// `PermissionDenied`; `Unimplemented` until phase 7.
    pub async fn counts(
        &self,
        ctx: &SecurityContext,
        election_id: Uuid,
    ) -> Result<BallotCounts, CanonicalError> {
        self.stub(ctx, &SEALED_BALLOT, actions::COUNT, Some(election_id))
            .await
    }

    /// See [`vh_ballot_box_sdk::BallotBoxApi::list_sealed_ballots`].
    ///
    /// # Errors
    /// `PermissionDenied`; `Unimplemented` until phase 7.
    pub async fn sealed(
        &self,
        ctx: &SecurityContext,
        election_id: Uuid,
        _query: PageQuery,
    ) -> Result<SealedBallotPage, CanonicalError> {
        self.stub(ctx, &SEALED_BALLOT, actions::LIST, Some(election_id))
            .await
    }
}

#[cfg(test)]
#[path = "service_tests.rs"]
mod service_tests;
