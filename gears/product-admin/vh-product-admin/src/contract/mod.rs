//! The in-process implementation of [`ProductAdminApi`].

use std::sync::Arc;

use async_trait::async_trait;
use toolkit_canonical_errors::CanonicalError;
use toolkit_security::SecurityContext;
use uuid::Uuid;
use vh_product_admin_sdk::ProductAdminApi;
use vh_product_admin_sdk::models::{
    AdminItem, AdminPage, AdminQuery, AdminRegistry, AdminUpdate, AdminUpdateOutcome, AuditPage,
    AuditQuery, PlatformOverview,
};

use crate::domain::ProductAdminService;

/// [`ProductAdminApi`] over the domain service, with no serialization.
pub struct ProductAdminLocalClient {
    service: Arc<ProductAdminService>,
}

impl ProductAdminLocalClient {
    /// A client of `service`.
    #[must_use]
    pub fn new(service: Arc<ProductAdminService>) -> Self {
        Self { service }
    }
}

#[async_trait]
impl ProductAdminApi for ProductAdminLocalClient {
    async fn list_resource_types(
        &self,
        ctx: SecurityContext,
    ) -> Result<AdminRegistry, CanonicalError> {
        self.service.registry(&ctx).await
    }

    async fn search_resources(
        &self,
        ctx: SecurityContext,
        type_id: String,
        query: AdminQuery,
    ) -> Result<AdminPage, CanonicalError> {
        self.service.search(&ctx, type_id, query).await
    }

    async fn get_resource(
        &self,
        ctx: SecurityContext,
        type_id: String,
        id: Uuid,
    ) -> Result<AdminItem, CanonicalError> {
        self.service.get(&ctx, type_id, id).await
    }

    async fn update_resource(
        &self,
        ctx: SecurityContext,
        type_id: String,
        id: Uuid,
        update: AdminUpdate,
    ) -> Result<AdminUpdateOutcome, CanonicalError> {
        self.service.update(&ctx, type_id, id, update).await
    }

    async fn get_platform_overview(
        &self,
        ctx: SecurityContext,
    ) -> Result<PlatformOverview, CanonicalError> {
        self.service.overview(&ctx).await
    }

    async fn list_audit(
        &self,
        ctx: SecurityContext,
        query: AuditQuery,
    ) -> Result<AuditPage, CanonicalError> {
        self.service.audit(&ctx, query).await
    }
}
