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
