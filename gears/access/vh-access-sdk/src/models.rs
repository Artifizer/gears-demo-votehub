//! Models of the Access contract (docs/arch/authorization.md §2).
//!
//! Field names are the JSON names; timestamps are RFC 3339 UTC.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

/// A built-in role (PRD §2).
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, ToSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    /// Runs an organization or a unit of it.
    TenantAdmin,
    /// Creates and runs elections.
    ElectionManager,
    /// Votes.
    Voter,
    /// Reads elections, turnout and results.
    Observer,
    /// Reads audit records and deliveries.
    Auditor,
    /// Product administration at the root tenant; assigned by configuration only.
    ProductAdmin,
    /// Read-only product administration; assigned by configuration only.
    ProductSupport,
}

impl Role {
    /// The JSON name.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::TenantAdmin => "tenant_admin",
            Self::ElectionManager => "election_manager",
            Self::Voter => "voter",
            Self::Observer => "observer",
            Self::Auditor => "auditor",
            Self::ProductAdmin => "product_admin",
            Self::ProductSupport => "product_support",
        }
    }

    /// The role of a JSON name.
    #[must_use]
    pub fn parse(name: &str) -> Option<Self> {
        [
            Self::TenantAdmin,
            Self::ElectionManager,
            Self::Voter,
            Self::Observer,
            Self::Auditor,
            Self::ProductAdmin,
            Self::ProductSupport,
        ]
        .into_iter()
        .find(|role| role.as_str() == name)
    }

    /// Whether the role belongs to product administration (root tenant only).
    #[must_use]
    pub const fn is_product(self) -> bool {
        matches!(self, Self::ProductAdmin | Self::ProductSupport)
    }
}

/// Who holds a role.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum PrincipalKind {
    /// One user (Account Management user id).
    User,
    /// Every member of a user group and of its subgroups (Resource Group id).
    Group,
}

impl PrincipalKind {
    /// The JSON name.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::User => "user",
            Self::Group => "group",
        }
    }
}

/// A role to assign at a tenant; it applies in the tenant and its sub-tenants.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct NewRoleAssignment {
    /// Tenant the role is assigned at.
    pub tenant_id: Uuid,
    /// Role; the product roles are refused.
    pub role: Role,
    /// Kind of principal.
    pub principal_kind: PrincipalKind,
    /// User or group id.
    pub principal_id: Uuid,
    /// The one election collection the role is limited to; for `election_manager` only.
    /// Without it a manager runs every election of the tenant.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub collection_id: Option<Uuid>,
}

/// A role assignment.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct RoleAssignment {
    /// Assignment id.
    pub id: Uuid,
    /// Tenant the role is assigned at.
    pub tenant_id: Uuid,
    /// Role.
    pub role: Role,
    /// Kind of principal.
    pub principal_kind: PrincipalKind,
    /// User or group id.
    pub principal_id: Uuid,
    /// The election collection an `election_manager` is limited to, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub collection_id: Option<Uuid>,
    /// User who assigned it.
    pub assigned_by: Uuid,
    /// When.
    pub assigned_at: DateTime<Utc>,
}

/// Role assignments, oldest first.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct RoleAssignmentList {
    /// The assignments the caller may see.
    pub items: Vec<RoleAssignment>,
}

/// Which assignments to list.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, toolkit::QueryParams)]
pub struct AssignmentQuery {
    /// Only assignments made at this tenant (a UUID).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tenant_id: Option<String>,
}

/// A role at a tenant.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, toolkit::QueryParams)]
pub struct RoleHolderQuery {
    /// Tenant the role must apply in (a UUID).
    pub tenant_id: String,
    /// Name of a tenant role.
    pub role: String,
}

/// The users a role applies to in a tenant.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct RoleHolders {
    /// User ids, each once.
    pub user_ids: Vec<Uuid>,
}

/// A tenant where the caller holds a role, directly, through a group or inherited.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct TenantAccess {
    /// Tenant id.
    pub tenant_id: Uuid,
    /// Tenant name.
    pub name: String,
    /// Parent, when the caller may see it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent_id: Option<Uuid>,
    /// GTS tenant type: an organization, a unit of one, or the platform's root.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tenant_type: Option<String>,
    /// Roles in effect at the tenant.
    pub roles: Vec<Role>,
    /// The election collections `election_manager` is limited to here; empty when the
    /// role is not limited, or not held.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub collections: Vec<Uuid>,
}

/// A user group the caller belongs to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct MyGroup {
    /// Group id.
    pub id: Uuid,
    /// Group name.
    pub name: String,
    /// Group it is nested in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent_id: Option<Uuid>,
    /// Tenant of the group.
    pub tenant_id: Uuid,
}

/// The caller's own access: what the organization switcher and the panel switcher show.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct MyAccess {
    /// The caller.
    pub user_id: Uuid,
    /// The caller's own tenant.
    pub tenant_id: Uuid,
    /// The caller's own tenant first, then the others with a role, parents before
    /// children.
    pub tenants: Vec<TenantAccess>,
    /// The caller's groups, including the ones their groups are nested in.
    pub groups: Vec<MyGroup>,
}

// `OperationBuilder` accepts only DTOs marked as API DTOs; the derives above do the
// work, these are tag traits.
mod api_dto_markers {
    use toolkit::api::api_dto::{RequestApiDto, ResponseApiDto};

    use super::{
        AssignmentQuery, MyAccess, NewRoleAssignment, RoleAssignment, RoleAssignmentList,
        RoleHolderQuery, RoleHolders,
    };

    impl RequestApiDto for AssignmentQuery {}
    impl RequestApiDto for NewRoleAssignment {}
    impl ResponseApiDto for RoleAssignment {}
    impl ResponseApiDto for RoleAssignmentList {}
    impl ResponseApiDto for MyAccess {}
    impl RequestApiDto for RoleHolderQuery {}
    impl ResponseApiDto for RoleHolders {}
}

#[cfg(test)]
mod tests {
    use super::Role;

    #[test]
    fn a_role_name_round_trips() {
        for name in ["tenant_admin", "voter", "product_support"] {
            let role = Role::parse(name).unwrap();
            assert_eq!(role.as_str(), name);
            assert_eq!(serde_json::to_value(role).unwrap(), name);
        }
        assert_eq!(Role::parse("platform_operator"), None);
    }
}
