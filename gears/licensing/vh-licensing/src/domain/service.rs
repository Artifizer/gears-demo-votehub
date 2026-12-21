//! The Licensing service.
//!
//! Every method first asks the PDP (docs/arch/authorization.md §4), then, in phase 5,
//! answers `Unimplemented`. Phase 7 adds the catalog of PRD §10.1, plan assignment with
//! overrides, the `plan_changed` event, and the License Resolver plugin that answers
//! the platform's feature checks.

use authz_resolver_sdk::{PolicyEnforcer, ResourceType};
use toolkit_canonical_errors::CanonicalError;
use toolkit_macros::domain_model;
use toolkit_security::SecurityContext;
use uuid::Uuid;
use vh_gear_support::pep::{ACCESS_DENIED, RESOURCE_PROPERTIES};
use vh_licensing_sdk::LicenseResourceError;
use vh_licensing_sdk::gts::{CATALOG_TYPE, LICENSE_TYPE, actions};
use vh_licensing_sdk::models::{Catalog, License, NewAccount, PlanChange};

/// PEP descriptor of the catalog.
pub const CATALOG: ResourceType = ResourceType::from_static(CATALOG_TYPE, RESOURCE_PROPERTIES);
/// PEP descriptor of a licence.
pub const LICENSE: ResourceType = ResourceType::from_static(LICENSE_TYPE, RESOURCE_PROPERTIES);

/// Licensing operations behind [`vh_licensing_sdk::LicensingApi`].
#[domain_model]
pub struct LicensingService {
    enforcer: PolicyEnforcer,
}

impl LicensingService {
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
            LicenseResourceError::permission_denied()
                .with_reason(ACCESS_DENIED)
                .create()
        })
        .await?;
        Err(LicenseResourceError::unimplemented(format!(
            "{action} on {} is implemented in phase 7",
            resource.name()
        ))
        .create())
    }

    /// See [`vh_licensing_sdk::LicensingApi::get_catalog`].
    ///
    /// # Errors
    /// `PermissionDenied`; `Unimplemented` until phase 7.
    pub async fn catalog(&self, ctx: &SecurityContext) -> Result<Catalog, CanonicalError> {
        self.stub(ctx, &CATALOG, actions::GET, None).await
    }

    /// See [`vh_licensing_sdk::LicensingApi::get_license`].
    ///
    /// # Errors
    /// `PermissionDenied`; `Unimplemented` until phase 7.
    pub async fn license(&self, ctx: &SecurityContext) -> Result<License, CanonicalError> {
        self.stub(ctx, &LICENSE, actions::GET, None).await
    }

    /// See [`vh_licensing_sdk::LicensingApi::change_plan`].
    ///
    /// # Errors
    /// `PermissionDenied`; `Unimplemented` until phase 7.
    pub async fn change_plan(
        &self,
        ctx: &SecurityContext,
        _change: PlanChange,
    ) -> Result<License, CanonicalError> {
        self.stub(ctx, &LICENSE, actions::UPDATE, None).await
    }

    /// See [`vh_licensing_sdk::LicensingApi::provision_account`].
    ///
    /// # Errors
    /// `PermissionDenied`; `Unimplemented` until phase 7.
    pub async fn provision(
        &self,
        ctx: &SecurityContext,
        account: NewAccount,
    ) -> Result<License, CanonicalError> {
        self.stub(ctx, &LICENSE, actions::UPDATE, Some(account.account_id))
            .await
    }
}

#[cfg(test)]
#[path = "service_tests.rs"]
mod service_tests;
