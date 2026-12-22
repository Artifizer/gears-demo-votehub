//! The PEP call every VoteHub endpoint makes before it reads or writes (ADR-0004).
//!
//! The decision comes from the AuthZ Resolver (the interim PDP until RBAC ships). A
//! permit carries the row scope that the secure ORM applies to the query; the stubs of
//! phase 5 make the call and then answer `501`.

use authz_resolver_sdk::{AccessRequest, EnforcerError, PolicyEnforcer, ResourceType};
use toolkit_canonical_errors::CanonicalError;
use toolkit_security::{AccessScope, SecurityContext, pep_properties};
use uuid::Uuid;

/// Reason of a refusal by the PDP, in the problem details.
pub const ACCESS_DENIED: &str = "ACCESS_DENIED";

/// Properties every VoteHub resource type exposes to the PDP: the owning tenant (every
/// business row carries `owner_tenant_id`) and the row id.
pub const RESOURCE_PROPERTIES: &[&str] = &["owner_tenant_id", "id"];

/// Property that names the election collection of a row.
pub const COLLECTION_ID: &str = "collection_id";

/// Properties of the resource types whose rows belong to an election collection: a manager
/// may be limited to some collections (docs/arch/authorization.md §2.2).
pub const COLLECTED_PROPERTIES: &[&str] = &["owner_tenant_id", "id", COLLECTION_ID];

/// Whether `scope` permits a row of the tenant and the collection.
#[must_use]
pub fn permits_in_collection(
    scope: &AccessScope,
    owner_tenant_id: Uuid,
    collection_id: Option<Uuid>,
) -> bool {
    scope.is_unconstrained()
        || scope.constraints().iter().any(|constraint| {
            constraint.filters().iter().all(|filter| {
                let value = match filter.property() {
                    pep_properties::OWNER_TENANT_ID => Some(owner_tenant_id),
                    COLLECTION_ID => collection_id,
                    _ => None,
                };
                value.is_some_and(|value| filter.uuid_values().contains(&value))
            })
        })
}

/// Asks the PDP whether `ctx` may perform `action` on `resource` (one row when
/// `resource_id` is given) and returns the permitted scope.
///
/// # Errors
/// `denied()` when the PDP refuses or the permitted scope matches nothing;
/// `ServiceUnavailable` when the PDP cannot be reached; `Internal` otherwise.
pub async fn authorize(
    enforcer: &PolicyEnforcer,
    ctx: &SecurityContext,
    resource: &ResourceType,
    action: &str,
    resource_id: Option<Uuid>,
    denied: impl FnOnce() -> CanonicalError,
) -> Result<AccessScope, CanonicalError> {
    let request = AccessRequest::new().require_constraints(false);
    enforcer
        .access_scope_with(ctx, resource, action, resource_id, &request)
        .await
        .map_err(|err| to_canonical(&err, resource, action, denied))
}

/// Like [`authorize`], for an operation whose tenant is known before the row is read
/// (a creation, an account's licence): the PDP is told the owning tenant.
///
/// # Errors
/// As [`authorize`].
pub async fn authorize_in_tenant(
    enforcer: &PolicyEnforcer,
    ctx: &SecurityContext,
    resource: &ResourceType,
    action: &str,
    owner_tenant_id: Uuid,
    denied: impl FnOnce() -> CanonicalError,
) -> Result<AccessScope, CanonicalError> {
    let request = AccessRequest::new()
        .require_constraints(false)
        .resource_property(pep_properties::OWNER_TENANT_ID, owner_tenant_id);
    enforcer
        .access_scope_with(ctx, resource, action, None, &request)
        .await
        .map_err(|err| to_canonical(&err, resource, action, denied))
}

fn to_canonical(
    err: &EnforcerError,
    resource: &ResourceType,
    action: &str,
    denied: impl FnOnce() -> CanonicalError,
) -> CanonicalError {
    match err {
        EnforcerError::AccessDenied(_) => denied(),
        _ if err.is_pdp_unavailable() => CanonicalError::service_unavailable().create(),
        _ => CanonicalError::internal(format!(
            "authorization of {action} on {} failed",
            resource.name()
        ))
        .create(),
    }
}

#[cfg(test)]
mod tests {
    use toolkit_security::access_scope::{ScopeConstraint, ScopeFilter};

    use super::*;

    #[test]
    fn a_collection_counts_together_with_its_tenant() {
        let id = Uuid::from_u128;
        let scope = AccessScope::from_constraints(vec![
            ScopeConstraint::new(vec![ScopeFilter::in_uuids(
                pep_properties::OWNER_TENANT_ID,
                vec![id(1)],
            )]),
            ScopeConstraint::new(vec![
                ScopeFilter::in_uuids(pep_properties::OWNER_TENANT_ID, vec![id(2)]),
                ScopeFilter::eq(COLLECTION_ID, id(20)),
            ]),
        ]);
        for (tenant, collection, permitted) in [
            (1, None, true),
            (1, Some(20), true),
            (2, Some(20), true),
            (2, Some(21), false),
            (2, None, false),
            (3, Some(20), false),
        ] {
            assert_eq!(
                permits_in_collection(&scope, id(tenant), collection.map(id)),
                permitted,
                "{tenant} {collection:?}"
            );
        }
        assert!(permits_in_collection(
            &AccessScope::allow_all(),
            id(9),
            None
        ));
        assert!(!permits_in_collection(
            &AccessScope::deny_all(),
            id(1),
            None
        ));
    }
}
