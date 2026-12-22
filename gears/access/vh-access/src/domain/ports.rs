//! What the domain needs from storage, Tenant Resolver and Resource Group.

use async_trait::async_trait;
use toolkit_macros::domain_model;
use toolkit_security::AccessScope;
use uuid::Uuid;
use vh_access_sdk::models::{MyGroup, NewRoleAssignment, RoleAssignment};

/// A dependency failed; the decision or operation fails closed.
#[domain_model]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PortError(pub String);

impl std::fmt::Display for PortError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for PortError {}

/// Stored role assignments.
#[async_trait]
pub trait AssignmentStore: Send + Sync {
    /// Assignments held by the user or by any of the groups (decision input: unscoped).
    async fn held_by(
        &self,
        user_id: Uuid,
        group_ids: &[Uuid],
    ) -> Result<Vec<RoleAssignment>, PortError>;

    /// Assignments in `scope`, oldest first.
    async fn list(
        &self,
        scope: &AccessScope,
        tenant_id: Option<Uuid>,
    ) -> Result<Vec<RoleAssignment>, PortError>;

    /// Stores the assignment, or returns the equal one that exists.
    async fn insert(
        &self,
        scope: &AccessScope,
        assignment: NewRoleAssignment,
        assigned_by: Uuid,
    ) -> Result<RoleAssignment, PortError>;

    /// Deletes the assignment if it is in `scope`.
    async fn delete(&self, scope: &AccessScope, id: Uuid) -> Result<bool, PortError>;
}

/// A tenant as decisions see it.
#[domain_model]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TenantNode {
    /// Tenant id.
    pub id: Uuid,
    /// Tenant name (empty where the resolver gives only a reference).
    pub name: String,
    /// Parent.
    pub parent_id: Option<Uuid>,
    /// GTS tenant type.
    pub tenant_type: Option<String>,
}

/// The tenant tree and the group memberships.
#[async_trait]
pub trait Directory: Send + Sync {
    /// The tenant and its descendants, parents first; empty for an unknown tenant.
    /// `across_barriers` also descends into self-managed tenants.
    async fn subtree(&self, tenant_id: Uuid, across_barriers: bool)
    -> Result<Vec<Uuid>, PortError>;

    /// The tenant and its ancestors up to its account: where an assignment must be made
    /// to apply in the tenant. Empty for an unknown tenant.
    async fn lineage(&self, tenant_id: Uuid) -> Result<Vec<Uuid>, PortError>;

    /// The account of a tenant: its topmost ancestor below the root, or the tenant
    /// itself.
    async fn account_of(&self, tenant_id: Uuid) -> Result<Uuid, PortError>;

    /// The root tenant.
    async fn root(&self) -> Result<Uuid, PortError>;

    /// Names and parents of the tenants.
    async fn describe(&self, tenant_ids: &[Uuid]) -> Result<Vec<TenantNode>, PortError>;

    /// User groups the user is a member of, with all their ancestors.
    async fn groups_of(&self, user_id: Uuid) -> Result<Vec<MyGroup>, PortError>;

    /// Users who are members of the group or of any group below it.
    async fn members_of(&self, group_id: Uuid) -> Result<Vec<Uuid>, PortError>;

    /// The tenant of a user group; `None` for an unknown group or another group type.
    async fn group_tenant(&self, group_id: Uuid) -> Result<Option<Uuid>, PortError>;

    /// The tenant of an election collection; `None` for an unknown group or another
    /// group type.
    async fn collection_tenant(&self, group_id: Uuid) -> Result<Option<Uuid>, PortError>;
}
