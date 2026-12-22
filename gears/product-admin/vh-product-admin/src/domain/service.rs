//! The Product Admin service.
//!
//! Every method first asks the PDP with an admin resource type
//! (docs/arch/product-administration.md §3.2), then calls the providers of the gears, which
//! ask again: each is the PEP of its own data.

use std::sync::Arc;

use authz_resolver_sdk::{PolicyEnforcer, ResourceType};
use chrono::{DateTime, Utc};
use futures_util::future::{try_join, try_join_all};
use toolkit_canonical_errors::CanonicalError;
use toolkit_macros::domain_model;
use toolkit_security::{AccessScope, SecurityContext};
use uuid::Uuid;
use vh_gear_support::pep::{ACCESS_DENIED, RESOURCE_PROPERTIES};
use vh_product_admin_sdk::gts::{
    AUDIT_RECORD_TYPE, OVERVIEW_TYPE, REGISTRY_TYPE, actions, is_admin_type,
};
use vh_product_admin_sdk::models::{
    AdminItem, AdminPage, AdminQuery, AdminRegistry, AdminResourceType, AdminUpdate,
    AdminUpdateOutcome, AuditPage, AuditQuery, PlatformOverview,
};
use vh_product_admin_sdk::{AdminResourceError, AdminResourcesV1};

use super::changes::{Changes, Target};
use super::overview;
use super::ports::{AuditStore, Directory, Entry, Providers};

/// PEP descriptor of the registry.
pub const REGISTRY: ResourceType = ResourceType::from_static(REGISTRY_TYPE, RESOURCE_PROPERTIES);
/// PEP descriptor of the platform overview.
pub const OVERVIEW: ResourceType = ResourceType::from_static(OVERVIEW_TYPE, RESOURCE_PROPERTIES);
/// PEP descriptor of the product-admin audit.
pub const AUDIT_RECORD: ResourceType =
    ResourceType::from_static(AUDIT_RECORD_TYPE, RESOURCE_PROPERTIES);

/// Shortest and longest reason of an admin change (product-administration.md §3.3).
pub const REASON_CHARS: std::ops::RangeInclusive<usize> = 10..=500;

/// What stands around the service.
#[domain_model]
pub struct Around {
    /// The gears' providers.
    pub providers: Arc<dyn Providers>,
    /// Tenants and users.
    pub directory: Arc<dyn Directory>,
    /// The audit.
    pub audit: Arc<dyn AuditStore>,
}

/// Product Admin operations behind [`vh_product_admin_sdk::ProductAdminApi`].
#[domain_model]
pub struct ProductAdminService {
    enforcer: PolicyEnforcer,
    around: Around,
    changes: Changes,
    /// Finishes interrupted changes; its tenant is the root.
    identity: SecurityContext,
}

impl ProductAdminService {
    /// A service that asks `enforcer` before every operation and finishes interrupted
    /// changes as `identity`, whose tenant is the root.
    #[must_use]
    pub fn new(enforcer: PolicyEnforcer, around: Around, identity: SecurityContext) -> Self {
        let changes = Changes::new(Arc::clone(&around.audit), identity.clone());
        Self {
            enforcer,
            around,
            changes,
            identity,
        }
    }

    async fn authorize(
        &self,
        ctx: &SecurityContext,
        resource: &ResourceType,
        action: &str,
        id: Option<Uuid>,
    ) -> Result<AccessScope, CanonicalError> {
        vh_gear_support::authorize(&self.enforcer, ctx, resource, action, id, || {
            AdminResourceError::permission_denied()
                .with_reason(ACCESS_DENIED)
                .create()
        })
        .await
    }

    /// Every type with the provider that serves it.
    async fn types(
        &self,
        ctx: &SecurityContext,
    ) -> Result<Vec<(AdminResourceType, Arc<dyn AdminResourcesV1>)>, CanonicalError> {
        let mut types = Vec::new();
        for provider in self.around.providers.all().await? {
            for of in provider.describe(ctx).await? {
                types.push((of, Arc::clone(&provider)));
            }
        }
        types.sort_by(|(a, _), (b, _)| (&a.gear, &a.type_id).cmp(&(&b.gear, &b.type_id)));
        Ok(types)
    }

    async fn owner(
        &self,
        ctx: &SecurityContext,
        type_id: &str,
    ) -> Result<(AdminResourceType, Arc<dyn AdminResourcesV1>), CanonicalError> {
        let types = self.types(ctx).await?;
        types
            .into_iter()
            .find(|(of, _)| of.type_id == type_id)
            .ok_or_else(|| {
                AdminResourceError::not_found("no gear has this admin resource type")
                    .with_resource(type_id.to_owned())
                    .create()
            })
    }

    /// See [`vh_product_admin_sdk::ProductAdminApi::list_resource_types`].
    ///
    /// # Errors
    /// `PermissionDenied`.
    pub async fn registry(&self, ctx: &SecurityContext) -> Result<AdminRegistry, CanonicalError> {
        self.authorize(ctx, &REGISTRY, actions::DESCRIBE, None)
            .await?;
        let types = self.types(ctx).await?;
        Ok(AdminRegistry {
            types: types.into_iter().map(|(of, _)| of).collect(),
        })
    }

    /// See [`vh_product_admin_sdk::ProductAdminApi::search_resources`].
    ///
    /// # Errors
    /// `InvalidArgument`, `NotFound` for a type no gear has, `PermissionDenied`.
    pub async fn search(
        &self,
        ctx: &SecurityContext,
        type_id: String,
        query: AdminQuery,
    ) -> Result<AdminPage, CanonicalError> {
        let resource = admin_type(type_id)?;
        self.authorize(ctx, &resource, actions::LIST, None).await?;
        let (of, provider) = self.owner(ctx, resource.name()).await?;
        provider.list(ctx, &of.type_id, query).await
    }

    /// See [`vh_product_admin_sdk::ProductAdminApi::get_resource`].
    ///
    /// # Errors
    /// `InvalidArgument`, `NotFound`, `PermissionDenied`.
    pub async fn get(
        &self,
        ctx: &SecurityContext,
        type_id: String,
        id: Uuid,
    ) -> Result<AdminItem, CanonicalError> {
        let resource = admin_type(type_id)?;
        self.authorize(ctx, &resource, actions::GET, Some(id))
            .await?;
        let (of, provider) = self.owner(ctx, resource.name()).await?;
        provider.get(ctx, &of.type_id, id).await
    }

    /// See [`vh_product_admin_sdk::ProductAdminApi::update_resource`]. A missing or
    /// out-of-range reason is refused before any call.
    ///
    /// # Errors
    /// `InvalidArgument`, `NotFound`, `PermissionDenied`, `Aborted` (stale version), and
    /// what the gear's own rules refuse.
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
        let scope = self
            .authorize(ctx, &resource, actions::UPDATE, Some(id))
            .await?;
        let (of, provider) = self.owner(ctx, resource.name()).await?;
        let target = Target {
            provider: provider.as_ref(),
            of: &of,
            id,
        };
        self.changes
            .make(ctx, &scope, target, update, Utc::now())
            .await
    }

    /// See [`vh_product_admin_sdk::ProductAdminApi::get_platform_overview`].
    ///
    /// # Errors
    /// `PermissionDenied`.
    pub async fn overview(
        &self,
        ctx: &SecurityContext,
    ) -> Result<PlatformOverview, CanonicalError> {
        self.authorize(ctx, &OVERVIEW, actions::GET, None).await?;
        let today = Utc::now().date_naive();
        let since = overview::first_day(today);
        let providers = self.around.providers.all().await?;
        let figures = try_join_all(providers.iter().map(|gear| gear.figures(ctx, since)));
        let people = async {
            let root = self.identity.subject_tenant_id();
            let directory = &self.around.directory;
            let tenants = directory.tenants(ctx, root).await?;
            let ids: Vec<Uuid> = std::iter::once(root)
                .chain(tenants.iter().map(|tenant| tenant.id))
                .collect();
            let users = directory.users(ctx, &ids).await?;
            Ok((tenants, users))
        };
        let (figures, (tenants, users)) = try_join(figures, people).await?;
        Ok(overview::overview(figures, &tenants, users, today))
    }

    /// See [`vh_product_admin_sdk::ProductAdminApi::list_audit`].
    ///
    /// # Errors
    /// `InvalidArgument`, `PermissionDenied`.
    pub async fn audit(
        &self,
        ctx: &SecurityContext,
        query: AuditQuery,
    ) -> Result<AuditPage, CanonicalError> {
        let scope = self
            .authorize(ctx, &AUDIT_RECORD, actions::LIST, None)
            .await?;
        self.around.audit.list(&scope, &query).await
    }

    /// Finishes the changes from before `at` that have no outcome: the server stopped, or
    /// a gear did not answer.
    ///
    /// # Errors
    /// The audit cannot be read. A change that fails again stays for the next time.
    pub async fn reconcile(&self, at: DateTime<Utc>) -> Result<(), CanonicalError> {
        let identity = &self.identity;
        let scope = self
            .authorize(identity, &AUDIT_RECORD, actions::LIST, None)
            .await?;
        for entry in self.changes.unsettled(&scope, at).await? {
            let id = entry.record.id;
            match self.finish(&entry).await {
                Ok(()) => tracing::info!(audit_id = %id, "an interrupted change is finished"),
                Err(err) => {
                    tracing::warn!(audit_id = %id, error = %err, "an interrupted change is not finished");
                }
            }
        }
        Ok(())
    }

    async fn finish(&self, entry: &Entry) -> Result<(), CanonicalError> {
        let (record, identity) = (&entry.record, &self.identity);
        let resource = admin_type(record.target_type.clone())?;
        let id = Some(record.target_id);
        let scope = self
            .authorize(identity, &resource, actions::UPDATE, id)
            .await?;
        let (_, provider) = self.owner(identity, &record.target_type).await?;
        self.changes
            .send(identity, &scope, provider.as_ref(), entry)
            .await
            .map(drop)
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
