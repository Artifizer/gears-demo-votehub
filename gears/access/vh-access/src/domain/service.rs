//! Role assignments and the caller's own access behind [`vh_access_sdk::AccessApi`].

use std::collections::BTreeSet;
use std::sync::Arc;

use authz_resolver_sdk::{PolicyEnforcer, ResourceType};
use toolkit_canonical_errors::CanonicalError;
use toolkit_macros::domain_model;
use toolkit_security::{AccessScope, SecurityContext};
use uuid::Uuid;
use vh_access_sdk::RoleAssignmentResourceError;
use vh_access_sdk::gts::{ROLE_ASSIGNMENT_TYPE, actions};
use vh_access_sdk::models::{
    MyAccess, NewRoleAssignment, PrincipalKind, Role, RoleAssignment, RoleAssignmentList,
    RoleHolderQuery, RoleHolders, TenantAccess,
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
        let mut collections = self
            .decisions
            .collections_by_tenant(ctx.subject_id(), home)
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
                    collections: collections
                        .remove(&id)
                        .unwrap_or_default()
                        .into_iter()
                        .collect(),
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

    /// See [`vh_access_sdk::AccessApi::list_role_holders`].
    ///
    /// # Errors
    /// `InvalidArgument`, `PermissionDenied`, `Internal`.
    pub async fn role_holders(
        &self,
        ctx: &SecurityContext,
        query: &RoleHolderQuery,
    ) -> Result<RoleHolders, CanonicalError> {
        let tenant_id = Uuid::parse_str(&query.tenant_id)
            .map_err(|_| invalid("tenant_id", "a tenant id is a UUID", "INVALID_UUID"))?;
        let role = Role::parse(&query.role)
            .filter(|role| !role.is_product())
            .ok_or_else(|| invalid("role", "not a tenant role", "UNKNOWN_ROLE"))?;
        vh_gear_support::pep::authorize_in_tenant(
            &self.enforcer,
            ctx,
            &ASSIGNMENT,
            actions::LIST,
            tenant_id,
            denied,
        )
        .await?;
        let user_ids = self
            .holders(tenant_id, role)
            .await
            .map_err(|err| internal(&err))?;
        Ok(RoleHolders {
            user_ids: user_ids.into_iter().collect(),
        })
    }

    /// The other direction of [`DecisionPoint::held`]: from an assignment to its users.
    async fn holders(&self, tenant_id: Uuid, role: Role) -> Result<BTreeSet<Uuid>, PortError> {
        let lineage = self.directory.lineage(tenant_id).await?;
        if lineage.is_empty() {
            return Ok(BTreeSet::new());
        }
        let assigned = self
            .store
            .list(&AccessScope::for_tenants(lineage), None)
            .await?;
        let mut users = BTreeSet::new();
        for assignment in assigned.iter().filter(|a| a.role == role) {
            match assignment.principal_kind {
                PrincipalKind::User => {
                    users.insert(assignment.principal_id);
                }
                PrincipalKind::Group => {
                    users.extend(self.directory.members_of(assignment.principal_id).await?);
                }
            }
        }
        Ok(users)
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
            let owner = self.directory.group_tenant(assignment.principal_id).await;
            self.check_organization(owner, assignment.tenant_id, "principal_id")
                .await?;
        }
        if let Some(collection) = assignment.collection_id {
            if assignment.role != Role::ElectionManager {
                return Err(invalid(
                    "collection_id",
                    "only election managers are limited to a collection",
                    "NOT_LIMITABLE",
                ));
            }
            let owner = self.directory.collection_tenant(collection).await;
            self.check_organization(owner, assignment.tenant_id, "collection_id")
                .await?;
        }
        self.store
            .insert(&scope, assignment, ctx.subject_id())
            .await
            .map_err(|err| internal(&err))
    }

    /// A group that `field` names, of tenant `owner`, must belong to the same account, or
    /// the assignment would never apply to anyone or anything.
    async fn check_organization(
        &self,
        owner: Result<Option<Uuid>, PortError>,
        tenant_id: Uuid,
        field: &'static str,
    ) -> Result<(), CanonicalError> {
        let lookup = async {
            let Some(owner) = owner? else {
                return Ok(false);
            };
            Ok(self.directory.account_of(owner).await?
                == self.directory.account_of(tenant_id).await?)
        };
        if lookup.await.map_err(|err: PortError| internal(&err))? {
            Ok(())
        } else {
            Err(invalid(
                field,
                "not a group of this organization",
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
