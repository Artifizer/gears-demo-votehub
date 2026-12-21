//! The `AdminResourcesV1` provider of a gear (docs/arch/product-administration.md §3.1).
//!
//! A gear lists its admin resource types and calls [`register_provider`] in `init`; the
//! provider is registered in the `ClientHub` under the gear's provider plugin instance
//! (published with the gear's GTS documents), where Product Admin resolves it. In phase
//! 5 `describe` answers from the list and `list`, `get` and `update` ask the PDP with
//! the admin resource type, then answer `Unimplemented`; phase 7 gives each gear its
//! projections.

use std::sync::Arc;

use async_trait::async_trait;
use authz_resolver_sdk::{PolicyEnforcer, ResourceType};
use toolkit::GearCtx;
use toolkit::client_hub::ClientScope;
use toolkit_canonical_errors::CanonicalError;
use toolkit_security::SecurityContext;
use uuid::Uuid;
use vh_product_admin_sdk::gts::{actions, provider_instance};
use vh_product_admin_sdk::models::{
    AdminField, AdminItem, AdminPage, AdminQuery, AdminResourceType, AdminUpdate,
    AdminUpdateOutcome,
};
use vh_product_admin_sdk::{AdminResourceError, AdminResourcesV1};

use crate::pep::{ACCESS_DENIED, RESOURCE_PROPERTIES};

/// An admin resource type of a gear: its id, name, fields and the fields
/// `product_admin` may edit (none: read-only type).
#[derive(Debug, Clone, Copy)]
pub struct AdminType {
    /// GTS type id (`gts.vh.votehub.admin.*`).
    pub type_id: &'static str,
    /// Display name.
    pub display_name: &'static str,
    /// Fields of the projection, list columns in order.
    pub fields: &'static [&'static str],
    /// Editable fields.
    pub editable: &'static [&'static str],
}

impl AdminType {
    fn describe(&self, gear: &str) -> AdminResourceType {
        let mut supported = vec![actions::LIST.to_owned(), actions::GET.to_owned()];
        if !self.editable.is_empty() {
            supported.push(actions::UPDATE.to_owned());
        }
        AdminResourceType {
            type_id: self.type_id.to_owned(),
            display_name: self.display_name.to_owned(),
            gear: gear.to_owned(),
            fields: self
                .fields
                .iter()
                .map(|name| AdminField {
                    name: (*name).to_owned(),
                    read_only: !self.editable.contains(name),
                    searchable: false,
                    filterable: false,
                    list_column: true,
                })
                .collect(),
            actions: supported,
        }
    }
}

/// The phase-5 provider of one gear.
pub struct StubAdminResources {
    gear: &'static str,
    types: &'static [AdminType],
    enforcer: PolicyEnforcer,
}

impl StubAdminResources {
    /// A provider of `types` for `gear`, asking `enforcer`.
    #[must_use]
    pub fn new(gear: &'static str, types: &'static [AdminType], enforcer: PolicyEnforcer) -> Self {
        Self {
            gear,
            types,
            enforcer,
        }
    }

    /// Checks the type is the gear's and asks the PDP, then answers `Unimplemented`.
    async fn stub<T>(
        &self,
        ctx: &SecurityContext,
        type_id: &str,
        action: &str,
        id: Option<Uuid>,
    ) -> Result<T, CanonicalError> {
        let owned = self
            .types
            .iter()
            .find(|t| t.type_id == type_id)
            .ok_or_else(|| {
                AdminResourceError::not_found(format!(
                    "{type_id} is not an admin type of this gear"
                ))
                .with_resource(type_id.to_owned())
                .create()
            })?;
        let resource = ResourceType::from_static(owned.type_id, RESOURCE_PROPERTIES);
        crate::authorize(&self.enforcer, ctx, &resource, action, id, || {
            AdminResourceError::permission_denied()
                .with_reason(ACCESS_DENIED)
                .create()
        })
        .await?;
        Err(AdminResourceError::unimplemented(format!(
            "{action} on {type_id} is implemented in phase 7"
        ))
        .create())
    }
}

#[async_trait]
impl AdminResourcesV1 for StubAdminResources {
    /// Type metadata only, no tenant data: no PEP call here; Product Admin asks for the
    /// registry `describe` before it calls providers.
    async fn describe(
        &self,
        _ctx: &SecurityContext,
    ) -> Result<Vec<AdminResourceType>, CanonicalError> {
        Ok(self.types.iter().map(|t| t.describe(self.gear)).collect())
    }

    async fn list(
        &self,
        ctx: &SecurityContext,
        type_id: &str,
        _query: AdminQuery,
    ) -> Result<AdminPage, CanonicalError> {
        self.stub(ctx, type_id, actions::LIST, None).await
    }

    async fn get(
        &self,
        ctx: &SecurityContext,
        type_id: &str,
        id: Uuid,
    ) -> Result<AdminItem, CanonicalError> {
        self.stub(ctx, type_id, actions::GET, Some(id)).await
    }

    async fn update(
        &self,
        ctx: &SecurityContext,
        type_id: &str,
        id: Uuid,
        _update: AdminUpdate,
    ) -> Result<AdminUpdateOutcome, CanonicalError> {
        self.stub(ctx, type_id, actions::UPDATE, Some(id)).await
    }
}

/// Registers the provider of `gear` (GTS namespace `namespace`) in the `ClientHub`,
/// scoped by its provider plugin instance.
pub fn register_provider(
    ctx: &GearCtx,
    gear: &'static str,
    namespace: &str,
    types: &'static [AdminType],
) {
    let enforcer = PolicyEnforcer::from_hub(ctx.client_hub());
    let provider: Arc<dyn AdminResourcesV1> =
        Arc::new(StubAdminResources::new(gear, types, enforcer));
    ctx.client_hub().register_scoped::<dyn AdminResourcesV1>(
        ClientScope::gts_id(&provider_instance(namespace)),
        provider,
    );
}

#[cfg(all(test, feature = "test-util"))]
#[path = "admin_tests.rs"]
mod admin_tests;
