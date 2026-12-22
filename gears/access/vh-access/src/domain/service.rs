//! Role assignments and the caller's own access behind [`vh_access_sdk::AccessApi`].

use std::sync::Arc;

use authz_resolver_sdk::{PolicyEnforcer, ResourceType};
use toolkit_canonical_errors::CanonicalError;
use toolkit_macros::domain_model;
use toolkit_security::SecurityContext;
use uuid::Uuid;
use vh_access_sdk::RoleAssignmentResourceError;
use vh_access_sdk::gts::{ROLE_ASSIGNMENT_TYPE, actions};
use vh_access_sdk::models::{
    MyAccess, NewRoleAssignment, PrincipalKind, RoleAssignment, RoleAssignmentList, TenantAccess,
};
use vh_gear_support::pep::{ACCESS_DENIED, RESOURCE_PROPERTIES};

use super::DecisionPoint;
use super::ports::{AssignmentStore, Directory, PortError};

/// PEP descriptor of a role assignment.
pub const ASSIGNMENT: ResourceType =
    ResourceType::from_static(ROLE_ASSIGNMENT_TYPE, RESOURCE_PROPERTIES);

/// Access operations.
#[domain_model]
pub struct AccessService {
    enforcer: PolicyEnforcer,
    decisions: Arc<DecisionPoint>,
    store: Arc<dyn AssignmentStore>,
    directory: Arc<dyn Directory>,
}

impl AccessService {
    /// A service over the stored assignments.
    #[must_use]
    pub fn new(
        enforcer: PolicyEnforcer,
        decisions: Arc<DecisionPoint>,
        store: Arc<dyn AssignmentStore>,
        directory: Arc<dyn Directory>,
    ) -> Self {
        Self {
            enforcer,
            decisions,
            store,
            directory,
        }
    }

    /// See [`vh_access_sdk::AccessApi::get_my_access`].
    ///
    /// # Errors
    /// `Internal` when a dependency failed.
    pub async fn my_access(&self, ctx: &SecurityContext) -> Result<MyAccess, CanonicalError> {
        let home = ctx.subject_tenant_id();
        let roles = self
            .decisions
            .roles_by_tenant(ctx.subject_id(), home)
            .await
            .map_err(|err| internal(&err))?;
        let ids: Vec<Uuid> = roles.iter().map(|(id, _)| *id).collect();
        let nodes = self
            .directory
            .describe(&ids)
            .await
            .map_err(|err| internal(&err))?;
        let tenants = roles
            .into_iter()
            .filter_map(|(id, roles)| {
                let node = nodes.iter().find(|node| node.id == id)?;
                Some(TenantAccess {
                    tenant_id: id,
                    name: node.name.clone(),
                    parent_id: node.parent_id.filter(|parent| ids.contains(parent)),
                    tenant_type: node.tenant_type.clone(),
                    roles: roles.into_iter().collect(),
                })
            })
            .collect();
        let groups = self
            .directory
            .groups_of(ctx.subject_id())
            .await
            .map_err(|err| internal(&err))?;
        Ok(MyAccess {
            user_id: ctx.subject_id(),
            tenant_id: home,
            tenants,
            groups,
        })
    }

    /// See [`vh_access_sdk::AccessApi::list_assignments`].
    ///
    /// # Errors
    /// `InvalidArgument`, `PermissionDenied`, `Internal`.
    pub async fn list(
        &self,
        ctx: &SecurityContext,
        tenant_id: Option<&str>,
    ) -> Result<RoleAssignmentList, CanonicalError> {
        let tenant_id = tenant_id
            .map(Uuid::parse_str)
            .transpose()
            .map_err(|_| invalid("tenant_id", "a tenant id is a UUID", "INVALID_UUID"))?;
        let scope = vh_gear_support::authorize(
            &self.enforcer,
            ctx,
            &ASSIGNMENT,
            actions::LIST,
            None,
            denied,
        )
        .await?;
        let items = self
            .store
            .list(&scope, tenant_id)
            .await
            .map_err(|err| internal(&err))?;
        Ok(RoleAssignmentList { items })
    }

    /// See [`vh_access_sdk::AccessApi::assign_role`].
    ///
    /// # Errors
    /// `InvalidArgument`, `PermissionDenied`, `Internal`.
    pub async fn assign(
        &self,
        ctx: &SecurityContext,
        assignment: NewRoleAssignment,
    ) -> Result<RoleAssignment, CanonicalError> {
        let scope = vh_gear_support::pep::authorize_in_tenant(
            &self.enforcer,
            ctx,
            &ASSIGNMENT,
            actions::CREATE,
            assignment.tenant_id,
            denied,
        )
        .await?;
        if assignment.role.is_product() {
            return Err(invalid(
                "role",
                "product roles are assigned by configuration only",
                "PRODUCT_ROLE",
            ));
        }
        if assignment.principal_kind == PrincipalKind::Group {
            self.check_group(assignment.principal_id, assignment.tenant_id)
                .await?;
        }
        self.store
            .insert(&scope, assignment, ctx.subject_id())
            .await
            .map_err(|err| internal(&err))
    }

    /// A group must be a user group of the same account, or its members would never get
    /// the role.
    async fn check_group(&self, group_id: Uuid, tenant_id: Uuid) -> Result<(), CanonicalError> {
        let lookup = async {
            let Some(owner) = self.directory.group_tenant(group_id).await? else {
                return Ok(false);
            };
            Ok(self.directory.account_of(owner).await?
                == self.directory.account_of(tenant_id).await?)
        };
        if lookup.await.map_err(|err: PortError| internal(&err))? {
            Ok(())
        } else {
            Err(invalid(
                "principal_id",
                "not a user group of this organization",
                "UNKNOWN_GROUP",
            ))
        }
    }

    /// See [`vh_access_sdk::AccessApi::revoke_role`].
    ///
    /// # Errors
    /// `NotFound`, `PermissionDenied`, `Internal`.
    pub async fn revoke(&self, ctx: &SecurityContext, id: Uuid) -> Result<(), CanonicalError> {
        let scope = vh_gear_support::authorize(
            &self.enforcer,
            ctx,
            &ASSIGNMENT,
            actions::DELETE,
            Some(id),
            denied,
        )
        .await?;
        if self
            .store
            .delete(&scope, id)
            .await
            .map_err(|err| internal(&err))?
        {
            Ok(())
        } else {
            Err(
                RoleAssignmentResourceError::not_found("no such role assignment")
                    .with_resource(id.to_string())
                    .create(),
            )
        }
    }
}

fn denied() -> CanonicalError {
    RoleAssignmentResourceError::permission_denied()
        .with_reason(ACCESS_DENIED)
        .create()
}

fn invalid(field: &'static str, description: &'static str, reason: &'static str) -> CanonicalError {
    RoleAssignmentResourceError::invalid_argument()
        .with_field_violation(field, description, reason)
        .create()
}

fn internal(err: &PortError) -> CanonicalError {
    tracing::warn!(error = %err, "access operation failed");
    CanonicalError::internal("the access service failed").create()
}

#[cfg(test)]
#[path = "service_tests.rs"]
mod service_tests;
