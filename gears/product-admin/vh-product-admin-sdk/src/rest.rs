//! REST projection of [`ProductAdminApi`] under `/cf/product-admin/v1` (DESIGN §12).
//! `{type_id}` is the URL-encoded GTS type id.

use toolkit_canonical_errors::CanonicalError;
use toolkit_security::SecurityContext;
use uuid::Uuid;

use crate::contract::ProductAdminApi;
use crate::models::{
    AdminItem, AdminPage, AdminQuery, AdminRegistry, AdminUpdate, AdminUpdateOutcome, AuditPage,
    AuditQuery, PlatformOverview,
};

/// HTTP projection of [`ProductAdminApi`].
#[toolkit::rest_contract(
    base_path = "/product-admin/v1",
    visibility = "exposed",
    require_full_coverage
)]
pub trait ProductAdminApiRest: ProductAdminApi {
    #[get("/resources")]
    #[retryable]
    async fn list_resource_types(
        &self,
        ctx: SecurityContext,
    ) -> Result<AdminRegistry, CanonicalError>;

    #[get("/resources/{type_id}")]
    #[retryable]
    async fn search_resources(
        &self,
        ctx: SecurityContext,
        type_id: String,
        query: AdminQuery,
    ) -> Result<AdminPage, CanonicalError>;

    #[get("/resources/{type_id}/{id}")]
    #[retryable]
    async fn get_resource(
        &self,
        ctx: SecurityContext,
        type_id: String,
        id: Uuid,
    ) -> Result<AdminItem, CanonicalError>;

    #[patch("/resources/{type_id}/{id}")]
    async fn update_resource(
        &self,
        ctx: SecurityContext,
        type_id: String,
        id: Uuid,
        update: AdminUpdate,
    ) -> Result<AdminUpdateOutcome, CanonicalError>;

    #[get("/overview")]
    #[retryable]
    async fn get_platform_overview(
        &self,
        ctx: SecurityContext,
    ) -> Result<PlatformOverview, CanonicalError>;

    #[get("/audit")]
    #[retryable]
    async fn list_audit(
        &self,
        ctx: SecurityContext,
        query: AuditQuery,
    ) -> Result<AuditPage, CanonicalError>;
}
