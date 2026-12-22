//! REST projection of [`AccessApi`] under `/cf/access/v1` (DESIGN §12).

use toolkit_canonical_errors::CanonicalError;
use toolkit_security::SecurityContext;
use uuid::Uuid;

use crate::contract::AccessApi;
use crate::models::{
    AssignmentQuery, MyAccess, NewRoleAssignment, RoleAssignment, RoleAssignmentList,
    RoleHolderQuery, RoleHolders,
};

/// HTTP projection of [`AccessApi`].
#[toolkit::rest_contract(
    base_path = "/access/v1",
    visibility = "exposed",
    require_full_coverage
)]
pub trait AccessApiRest: AccessApi {
    #[get("/me")]
    #[retryable]
    async fn get_my_access(&self, ctx: SecurityContext) -> Result<MyAccess, CanonicalError>;

    #[get("/role-assignments")]
    #[retryable]
    async fn list_assignments(
        &self,
        ctx: SecurityContext,
        query: AssignmentQuery,
    ) -> Result<RoleAssignmentList, CanonicalError>;

    #[get("/role-holders")]
    #[retryable]
    #[internal]
    async fn list_role_holders(
        &self,
        ctx: SecurityContext,
        query: RoleHolderQuery,
    ) -> Result<RoleHolders, CanonicalError>;

    #[post("/role-assignments")]
    async fn assign_role(
        &self,
        ctx: SecurityContext,
        assignment: NewRoleAssignment,
    ) -> Result<RoleAssignment, CanonicalError>;

    #[delete("/role-assignments/{id}")]
    async fn revoke_role(&self, ctx: SecurityContext, id: Uuid) -> Result<(), CanonicalError>;
}
