//! `AccessApi`: role assignments and the caller's own access.

use toolkit_canonical_errors::CanonicalError;
use toolkit_security::SecurityContext;
use uuid::Uuid;

use crate::models::{
    AssignmentQuery, MyAccess, NewRoleAssignment, RoleAssignment, RoleAssignmentList,
    RoleHolderQuery, RoleHolders,
};

/// VoteHub roles (DESIGN §6.3).
#[toolkit::contract(gear = "access", version = "v1")]
pub trait AccessApi: Send + Sync {
    /// The caller's tenants and roles. Any signed-in user; no PEP call, the answer holds
    /// only the caller's own data.
    ///
    /// # Errors
    /// `ServiceUnavailable`.
    #[idempotency(SafeRead)]
    async fn get_my_access(&self, ctx: SecurityContext) -> Result<MyAccess, CanonicalError>;

    /// Role assignments of the tenants the caller administers. PEP: role assignment
    /// `list`.
    ///
    /// # Errors
    /// `PermissionDenied`.
    #[idempotency(SafeRead)]
    async fn list_assignments(
        &self,
        ctx: SecurityContext,
        query: AssignmentQuery,
    ) -> Result<RoleAssignmentList, CanonicalError>;

    /// The users who hold a role in a tenant: directly, through a group or a parent
    /// group, assigned there or above it, for Election Manager's eligibility snapshot
    /// (internal). PEP: role assignment `list` in the tenant.
    ///
    /// # Errors
    /// `InvalidArgument`, `PermissionDenied`.
    #[idempotency(SafeRead)]
    async fn list_role_holders(
        &self,
        ctx: SecurityContext,
        query: RoleHolderQuery,
    ) -> Result<RoleHolders, CanonicalError>;

    /// Assigns a role to a user or a user group at a tenant. PEP: role assignment
    /// `create` in the tenant. Assigning the same role again returns the assignment that
    /// exists.
    ///
    /// # Errors
    /// `InvalidArgument` (product role, group of another account), `PermissionDenied`.
    #[idempotency(IdempotentWrite)]
    async fn assign_role(
        &self,
        ctx: SecurityContext,
        assignment: NewRoleAssignment,
    ) -> Result<RoleAssignment, CanonicalError>;

    /// Withdraws an assignment. PEP: role assignment `delete`.
    ///
    /// # Errors
    /// `NotFound`, `PermissionDenied`.
    #[idempotency(IdempotentWrite)]
    async fn revoke_role(&self, ctx: SecurityContext, id: Uuid) -> Result<(), CanonicalError>;
}
