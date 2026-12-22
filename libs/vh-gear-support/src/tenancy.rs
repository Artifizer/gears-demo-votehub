//! The account of a tenant: the organization (self-managed tenant below the root) that
//! holds the licence and that a user belongs to (docs/arch/multi-tenancy.md).

use tenant_resolver_sdk::{
    BarrierMode, GetAncestorsOptions, TenantId, TenantResolverClient, TenantResolverError,
};
use toolkit_security::SecurityContext;
use uuid::Uuid;

/// The account of `tenant_id`; the tenant itself when nothing is above it up to the
/// barrier, or when it is unknown.
///
/// # Errors
/// Tenant Resolver failed.
pub async fn account_of(
    tenants: &dyn TenantResolverClient,
    tenant_id: Uuid,
) -> Result<Uuid, TenantResolverError> {
    let options = GetAncestorsOptions {
        barrier_mode: BarrierMode::Respect,
    };
    match tenants
        .get_ancestors(&SecurityContext::anonymous(), TenantId(tenant_id), &options)
        .await
    {
        // Traversal stops at the self-managed organization, the topmost entry.
        Ok(found) => Ok(found
            .ancestors
            .last()
            .map_or(tenant_id, |tenant| tenant.id.0)),
        Err(TenantResolverError::TenantNotFound { .. }) => Ok(tenant_id),
        Err(err) => Err(err),
    }
}
