//! The in-process implementation of [`AccessApi`].

use std::sync::Arc;

use async_trait::async_trait;
use toolkit_canonical_errors::CanonicalError;
use toolkit_security::SecurityContext;
use uuid::Uuid;
use vh_access_sdk::AccessApi;
use vh_access_sdk::models::{
    AssignmentQuery, MyAccess, NewRoleAssignment, RoleAssignment, RoleAssignmentList,
    RoleHolderQuery, RoleHolders,
};

use crate::domain::AccessService;

/// [`AccessApi`] over the domain service, with no serialization.
pub struct AccessLocalClient {
    service: Arc<AccessService>,
}

impl AccessLocalClient {
    /// A client of `service`.
    #[must_use]
    pub fn new(service: Arc<AccessService>) -> Self {
        Self { service }
    }
}

#[async_trait]
impl AccessApi for AccessLocalClient {
    async fn get_my_access(&self, ctx: SecurityContext) -> Result<MyAccess, CanonicalError> {
        self.service.my_access(&ctx).await
    }

    async fn list_assignments(
        &self,
        ctx: SecurityContext,
        query: AssignmentQuery,
    ) -> Result<RoleAssignmentList, CanonicalError> {
        self.service.list(&ctx, query.tenant_id.as_deref()).await
    }

    async fn list_role_holders(
        &self,
        ctx: SecurityContext,
        query: RoleHolderQuery,
    ) -> Result<RoleHolders, CanonicalError> {
        self.service.role_holders(&ctx, &query).await
    }

    async fn assign_role(
        &self,
        ctx: SecurityContext,
        assignment: NewRoleAssignment,
    ) -> Result<RoleAssignment, CanonicalError> {
        self.service.assign(&ctx, assignment).await
    }

    async fn revoke_role(&self, ctx: SecurityContext, id: Uuid) -> Result<(), CanonicalError> {
        self.service.revoke(&ctx, id).await
    }
}
