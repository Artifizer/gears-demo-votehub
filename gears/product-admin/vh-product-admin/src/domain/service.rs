//! The Product Admin service.
//!
//! Every method first asks the PDP with an admin resource type
//! (docs/arch/product-administration.md §3.2), then, in phase 5, answers
//! `Unimplemented`. Phase 7 resolves the providers listed in Types Registry, writes the
//! audit before each change, and builds the overview from events.

use authz_resolver_sdk::{PolicyEnforcer, ResourceType};
use toolkit_canonical_errors::CanonicalError;
use toolkit_macros::domain_model;
use toolkit_security::SecurityContext;
use uuid::Uuid;
use vh_gear_support::pep::{ACCESS_DENIED, RESOURCE_PROPERTIES};
use vh_product_admin_sdk::AdminResourceError;
use vh_product_admin_sdk::gts::{
    AUDIT_RECORD_TYPE, OVERVIEW_TYPE, REGISTRY_TYPE, actions, is_admin_type,
};
use vh_product_admin_sdk::models::{
    AdminItem, AdminPage, AdminQuery, AdminRegistry, AdminUpdate, AdminUpdateOutcome, AuditPage,
    AuditQuery, PlatformOverview,
};

/// PEP descriptor of the registry.
pub const REGISTRY: ResourceType = ResourceType::from_static(REGISTRY_TYPE, RESOURCE_PROPERTIES);
/// PEP descriptor of the platform overview.
pub const OVERVIEW: ResourceType = ResourceType::from_static(OVERVIEW_TYPE, RESOURCE_PROPERTIES);
/// PEP descriptor of the product-admin audit.
pub const AUDIT_RECORD: ResourceType =
    ResourceType::from_static(AUDIT_RECORD_TYPE, RESOURCE_PROPERTIES);

/// Shortest and longest reason of an admin change (product-administration.md §3.3).
pub const REASON_CHARS: std::ops::RangeInclusive<usize> = 10..=500;

/// Product Admin operations behind [`vh_product_admin_sdk::ProductAdminApi`].
#[domain_model]
pub struct ProductAdminService {
    enforcer: PolicyEnforcer,
}

impl ProductAdminService {
    /// A service that asks `enforcer` before every operation.
    #[must_use]
    pub fn new(enforcer: PolicyEnforcer) -> Self {
        Self { enforcer }
    }

    /// Authorizes, then answers that the operation is not implemented yet.
    async fn stub<T>(
        &self,
        ctx: &SecurityContext,
        resource: &ResourceType,
        action: &str,
        id: Option<Uuid>,
    ) -> Result<T, CanonicalError> {
        vh_gear_support::authorize(&self.enforcer, ctx, resource, action, id, || {
            AdminResourceError::permission_denied()
                .with_reason(ACCESS_DENIED)
                .create()
        })
        .await?;
        Err(AdminResourceError::unimplemented(format!(
            "{action} on {} is implemented in phase 7",
            resource.name()
        ))
        .create())
    }

    /// See [`vh_product_admin_sdk::ProductAdminApi::list_resource_types`].
    ///
    /// # Errors
    /// `PermissionDenied`; `Unimplemented` until phase 7.
    pub async fn registry(&self, ctx: &SecurityContext) -> Result<AdminRegistry, CanonicalError> {
        self.stub(ctx, &REGISTRY, actions::DESCRIBE, None).await
    }

    /// See [`vh_product_admin_sdk::ProductAdminApi::search_resources`].
    ///
    /// # Errors
    /// `InvalidArgument`, `PermissionDenied`; `Unimplemented` until phase 7.
    pub async fn search(
        &self,
        ctx: &SecurityContext,
        type_id: String,
        _query: AdminQuery,
    ) -> Result<AdminPage, CanonicalError> {
        let resource = admin_type(type_id)?;
        self.stub(ctx, &resource, actions::LIST, None).await
    }

    /// See [`vh_product_admin_sdk::ProductAdminApi::get_resource`].
    ///
    /// # Errors
    /// `InvalidArgument`, `PermissionDenied`; `Unimplemented` until phase 7.
    pub async fn get(
        &self,
        ctx: &SecurityContext,
        type_id: String,
        id: Uuid,
    ) -> Result<AdminItem, CanonicalError> {
        let resource = admin_type(type_id)?;
        self.stub(ctx, &resource, actions::GET, Some(id)).await
    }

    /// See [`vh_product_admin_sdk::ProductAdminApi::update_resource`]. A missing or
    /// out-of-range reason is refused before any call.
    ///
    /// # Errors
    /// `InvalidArgument`, `PermissionDenied`; `Unimplemented` until phase 7.
    pub async fn update(
        &self,
        ctx: &SecurityContext,
        type_id: String,
        id: Uuid,
        update: AdminUpdate,
    ) -> Result<AdminUpdateOutcome, CanonicalError> {
        let resource = admin_type(type_id)?;
        if !REASON_CHARS.contains(&update.reason.trim().chars().count()) {
            return Err(AdminResourceError::invalid_argument()
                .with_field_violation(
                    "reason",
                    "a reason of 10 to 500 characters is required",
                    "REASON_REQUIRED",
                )
                .create());
        }
        self.stub(ctx, &resource, actions::UPDATE, Some(id)).await
    }

    /// See [`vh_product_admin_sdk::ProductAdminApi::get_platform_overview`].
    ///
    /// # Errors
    /// `PermissionDenied`; `Unimplemented` until phase 7.
    pub async fn overview(
        &self,
        ctx: &SecurityContext,
    ) -> Result<PlatformOverview, CanonicalError> {
        self.stub(ctx, &OVERVIEW, actions::GET, None).await
    }

    /// See [`vh_product_admin_sdk::ProductAdminApi::list_audit`].
    ///
    /// # Errors
    /// `PermissionDenied`; `Unimplemented` until phase 7.
    pub async fn audit(
        &self,
        ctx: &SecurityContext,
        _query: AuditQuery,
    ) -> Result<AuditPage, CanonicalError> {
        self.stub(ctx, &AUDIT_RECORD, actions::LIST, None).await
    }
}

/// The PEP descriptor of a requested admin type; Product Admin serves only
/// `gts.vh.votehub.admin.*` type ids.
///
/// # Errors
/// `InvalidArgument` for any other id.
pub fn admin_type(type_id: String) -> Result<ResourceType, CanonicalError> {
    let valid = is_admin_type(&type_id)
        && type_id.ends_with('~')
        && ::gts::GtsId::try_new(&type_id).is_ok();
    if !valid {
        return Err(AdminResourceError::invalid_argument()
            .with_field_violation(
                "type_id",
                "expected an admin resource type id, under gts.vh.votehub.admin.*",
                "NOT_AN_ADMIN_TYPE",
            )
            .create());
    }
    Ok(ResourceType::new(type_id, RESOURCE_PROPERTIES))
}

#[cfg(test)]
#[path = "service_tests.rs"]
mod service_tests;
