//! The Election Manager service.
//!
//! Every method first asks the PDP (resource type and action as in
//! docs/arch/authorization.md §4), then, in phase 5, answers `Unimplemented`. Phase 7
//! replaces the second step with the state machine of DESIGN §7.1, applying the
//! returned scope through the secure ORM.

use authz_resolver_sdk::{PolicyEnforcer, ResourceType};
use toolkit_canonical_errors::CanonicalError;
use toolkit_macros::domain_model;
use toolkit_security::SecurityContext;
use uuid::Uuid;
use vh_elections_sdk::ElectionResourceError;
use vh_elections_sdk::gts::{ELECTION_TYPE, ELIGIBILITY_TYPE, actions};
use vh_elections_sdk::models::{
    Election, ElectionPage, ElectionPatch, Eligibility, EligibilityQuery, ListQuery, NewElection,
    SnapshotMembership, VoterElectionPage, VotingView,
};
use vh_gear_support::pep::{ACCESS_DENIED, RESOURCE_PROPERTIES};

/// PEP descriptor of an election.
pub const ELECTION: ResourceType = ResourceType::from_static(ELECTION_TYPE, RESOURCE_PROPERTIES);
/// PEP descriptor of an election's eligibility.
pub const ELIGIBILITY: ResourceType =
    ResourceType::from_static(ELIGIBILITY_TYPE, RESOURCE_PROPERTIES);

/// Election Manager operations behind [`vh_elections_sdk::ElectionsApi`].
#[domain_model]
pub struct ElectionService {
    enforcer: PolicyEnforcer,
}

impl ElectionService {
    /// A service that asks `enforcer` before every operation.
    #[must_use]
    pub fn new(enforcer: PolicyEnforcer) -> Self {
        Self { enforcer }
    }

    async fn authorize(
        &self,
        ctx: &SecurityContext,
        resource: &ResourceType,
        action: &str,
        id: Option<Uuid>,
    ) -> Result<(), CanonicalError> {
        vh_gear_support::authorize(&self.enforcer, ctx, resource, action, id, || {
            ElectionResourceError::permission_denied()
                .with_reason(ACCESS_DENIED)
                .create()
        })
        .await
        .map(drop)
    }

    /// Authorizes, then answers that the operation is not implemented yet.
    async fn stub<T>(
        &self,
        ctx: &SecurityContext,
        resource: &ResourceType,
        action: &str,
        id: Option<Uuid>,
    ) -> Result<T, CanonicalError> {
        self.authorize(ctx, resource, action, id).await?;
        Err(ElectionResourceError::unimplemented(format!(
            "{action} on {} is implemented in phase 7",
            resource.name()
        ))
        .create())
    }

    /// See [`vh_elections_sdk::ElectionsApi::create_election`].
    ///
    /// # Errors
    /// `PermissionDenied`; `Unimplemented` until phase 7.
    pub async fn create(
        &self,
        ctx: &SecurityContext,
        _election: NewElection,
    ) -> Result<Election, CanonicalError> {
        self.stub(ctx, &ELECTION, actions::CREATE, None).await
    }

    /// See [`vh_elections_sdk::ElectionsApi::list_elections`].
    ///
    /// # Errors
    /// `PermissionDenied`; `Unimplemented` until phase 7.
    pub async fn list(
        &self,
        ctx: &SecurityContext,
        _query: ListQuery,
    ) -> Result<ElectionPage, CanonicalError> {
        self.stub(ctx, &ELECTION, actions::LIST, None).await
    }

    /// See [`vh_elections_sdk::ElectionsApi::get_election`].
    ///
    /// # Errors
    /// `PermissionDenied`; `Unimplemented` until phase 7.
    pub async fn get(&self, ctx: &SecurityContext, id: Uuid) -> Result<Election, CanonicalError> {
        self.stub(ctx, &ELECTION, actions::GET, Some(id)).await
    }

    /// See [`vh_elections_sdk::ElectionsApi::update_election`].
    ///
    /// # Errors
    /// `PermissionDenied`; `Unimplemented` until phase 7.
    pub async fn update(
        &self,
        ctx: &SecurityContext,
        id: Uuid,
        _patch: ElectionPatch,
    ) -> Result<Election, CanonicalError> {
        self.stub(ctx, &ELECTION, actions::UPDATE, Some(id)).await
    }

    /// See [`vh_elections_sdk::ElectionsApi::delete_election`].
    ///
    /// # Errors
    /// `PermissionDenied`; `Unimplemented` until phase 7.
    pub async fn delete(&self, ctx: &SecurityContext, id: Uuid) -> Result<(), CanonicalError> {
        self.stub(ctx, &ELECTION, actions::DELETE, Some(id)).await
    }

    /// A lifecycle transition (`schedule`, `unschedule`, `open`, `close`, `release`).
    ///
    /// # Errors
    /// `PermissionDenied`; `Unimplemented` until phase 7.
    pub async fn transition(
        &self,
        ctx: &SecurityContext,
        id: Uuid,
        action: &'static str,
    ) -> Result<Election, CanonicalError> {
        self.stub(ctx, &ELECTION, action, Some(id)).await
    }

    /// See [`vh_elections_sdk::ElectionsApi::get_eligibility`]: `get` for the count,
    /// and `list` as well when the members are asked.
    ///
    /// # Errors
    /// `PermissionDenied`; `Unimplemented` until phase 7.
    pub async fn eligibility(
        &self,
        ctx: &SecurityContext,
        id: Uuid,
        query: EligibilityQuery,
    ) -> Result<Eligibility, CanonicalError> {
        if query.members == Some(true) {
            self.authorize(ctx, &ELIGIBILITY, actions::LIST, Some(id))
                .await?;
        }
        self.stub(ctx, &ELIGIBILITY, actions::GET, Some(id)).await
    }

    /// See [`vh_elections_sdk::ElectionsApi::my_elections`].
    ///
    /// # Errors
    /// `PermissionDenied`; `Unimplemented` until phase 7.
    pub async fn mine(
        &self,
        ctx: &SecurityContext,
        _query: ListQuery,
    ) -> Result<VoterElectionPage, CanonicalError> {
        self.stub(ctx, &ELECTION, actions::LIST_ELIGIBLE, None)
            .await
    }

    /// See [`vh_elections_sdk::ElectionsApi::get_for_voting`].
    ///
    /// # Errors
    /// `PermissionDenied`; `Unimplemented` until phase 7.
    pub async fn for_voting(
        &self,
        ctx: &SecurityContext,
        id: Uuid,
    ) -> Result<VotingView, CanonicalError> {
        self.stub(ctx, &ELECTION, actions::GET_ELIGIBLE, Some(id))
            .await
    }

    /// See [`vh_elections_sdk::ElectionsApi::is_in_snapshot`].
    ///
    /// # Errors
    /// `PermissionDenied`; `Unimplemented` until phase 7.
    pub async fn in_snapshot(
        &self,
        ctx: &SecurityContext,
        id: Uuid,
        _user_id: Uuid,
    ) -> Result<SnapshotMembership, CanonicalError> {
        self.stub(ctx, &ELECTION, actions::GET_ELIGIBLE, Some(id))
            .await
    }
}

#[cfg(test)]
#[path = "service_tests.rs"]
mod service_tests;
