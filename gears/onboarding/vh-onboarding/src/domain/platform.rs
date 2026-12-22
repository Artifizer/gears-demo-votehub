//! What Onboarding asks of the platform and of the other VoteHub gears.

use std::collections::HashSet;

use async_trait::async_trait;
use toolkit_canonical_errors::CanonicalError;
use toolkit_macros::domain_model;
use toolkit_security::SecurityContext;
use uuid::Uuid;
use vh_access_sdk::models::NewRoleAssignment;
use vh_ballot_box_sdk::models::{BallotForm, NewBallot};
use vh_elections_sdk::models::{ElectionStatus, NewElection};
use vh_licensing_sdk::models::PlanId;

/// A tenant to create.
#[domain_model]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewTenant {
    /// Its id.
    pub id: Uuid,
    /// Parent.
    pub parent_id: Uuid,
    /// Name.
    pub name: String,
    /// An organization (self-managed) or a department inside one.
    pub organization: bool,
    /// An existing identity-provider user to bind to the tenant (social sign-up).
    pub admin_user_id: Option<Uuid>,
}

/// A user to create; the email is also the username unless `username` is set.
#[domain_model]
#[derive(Clone, PartialEq, Eq)]
pub struct NewUser {
    /// Username.
    pub username: String,
    /// Email.
    pub email: String,
    /// Given name.
    pub first_name: String,
    /// Family name.
    pub last_name: String,
    /// Password; `None` when the user chooses it from an email link.
    pub password: Option<String>,
}

impl std::fmt::Debug for NewUser {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("NewUser")
            .field("username", &self.username)
            .field("password", &self.password.as_ref().map(|_| "<redacted>"))
            .finish_non_exhaustive()
    }
}

/// What a group holds.
#[domain_model]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GroupKind {
    /// Users.
    Users,
    /// Elections: an election collection.
    Elections,
}

/// A group to create.
#[domain_model]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewGroup {
    /// What it holds.
    pub kind: GroupKind,
    /// Its id.
    pub id: Uuid,
    /// Tenant.
    pub tenant_id: Uuid,
    /// Parent group.
    pub parent_id: Option<Uuid>,
    /// Name.
    pub name: String,
}

/// Account Management, Resource Group, Access, Licensing, Election Manager and Ballot Box,
/// each asked in the context of `ctx`: they make their own access decisions.
#[async_trait]
pub trait Platform: Send + Sync {
    /// Whether the tenant exists.
    async fn tenant_exists(&self, ctx: &SecurityContext, id: Uuid) -> Result<bool, CanonicalError>;
    /// Creates a tenant.
    async fn create_tenant(
        &self,
        ctx: &SecurityContext,
        tenant: NewTenant,
    ) -> Result<(), CanonicalError>;
    /// Deletes a tenant that holds nothing yet (compensation).
    async fn delete_tenant(&self, ctx: &SecurityContext, id: Uuid) -> Result<(), CanonicalError>;
    /// Creates a user in the tenant.
    async fn create_user(
        &self,
        ctx: &SecurityContext,
        tenant_id: Uuid,
        user: NewUser,
    ) -> Result<Uuid, CanonicalError>;
    /// The tenant's user with this username.
    async fn find_user(
        &self,
        ctx: &SecurityContext,
        tenant_id: Uuid,
        username: &str,
    ) -> Result<Option<Uuid>, CanonicalError>;
    /// The usernames and emails of the tenant's users, in lower case.
    async fn user_addresses(
        &self,
        ctx: &SecurityContext,
        tenant_id: Uuid,
    ) -> Result<HashSet<String>, CanonicalError>;
    /// Deletes a user (compensation).
    async fn delete_user(
        &self,
        ctx: &SecurityContext,
        tenant_id: Uuid,
        user_id: Uuid,
    ) -> Result<(), CanonicalError>;
    /// Assigns a role.
    async fn assign_role(
        &self,
        ctx: &SecurityContext,
        assignment: NewRoleAssignment,
    ) -> Result<(), CanonicalError>;
    /// Gives a new account the default plan.
    async fn license(&self, ctx: &SecurityContext, account_id: Uuid) -> Result<(), CanonicalError>;
    /// Sets the plan of the account `ctx` belongs to.
    async fn change_plan(&self, ctx: &SecurityContext, plan: PlanId) -> Result<(), CanonicalError>;
    /// Creates a group unless it exists.
    async fn ensure_group(
        &self,
        ctx: &SecurityContext,
        group: NewGroup,
    ) -> Result<(), CanonicalError>;
    /// The tenant's election with the title, and its status.
    async fn find_election(
        &self,
        ctx: &SecurityContext,
        tenant_id: Uuid,
        title: &str,
    ) -> Result<Option<(Uuid, ElectionStatus)>, CanonicalError>;
    /// Creates a draft.
    async fn create_election(
        &self,
        ctx: &SecurityContext,
        election: NewElection,
    ) -> Result<Uuid, CanonicalError>;
    /// Schedules a draft.
    async fn schedule_election(
        &self,
        ctx: &SecurityContext,
        id: Uuid,
    ) -> Result<(), CanonicalError>;
    /// Opens a draft.
    async fn open_election(&self, ctx: &SecurityContext, id: Uuid) -> Result<(), CanonicalError>;
    /// Closes an open election.
    async fn close_election(&self, ctx: &SecurityContext, id: Uuid) -> Result<(), CanonicalError>;
    /// Releases the results of a closed election; `FailedPrecondition` until its ballots
    /// are counted.
    async fn release_election(&self, ctx: &SecurityContext, id: Uuid)
    -> Result<(), CanonicalError>;
    /// The ballot form of the voter `ctx` stands for.
    async fn ballot_form(
        &self,
        ctx: &SecurityContext,
        election_id: Uuid,
    ) -> Result<BallotForm, CanonicalError>;
    /// Casts the ballot of the voter `ctx` stands for.
    async fn cast_ballot(
        &self,
        ctx: &SecurityContext,
        election_id: Uuid,
        ballot: NewBallot,
    ) -> Result<(), CanonicalError>;
    /// Deletes a draft (compensation).
    async fn delete_election(&self, ctx: &SecurityContext, id: Uuid) -> Result<(), CanonicalError>;
    /// Puts a user in a group; a no-op for a member.
    async fn ensure_member(
        &self,
        ctx: &SecurityContext,
        group_id: Uuid,
        user_id: Uuid,
    ) -> Result<(), CanonicalError>;
}
