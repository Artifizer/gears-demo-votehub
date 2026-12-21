//! `ProductAdminApi`: the API of the product panel (`/product` in the SPA).
//!
//! Every method takes the caller's `SecurityContext`; Product Admin asks the PDP with
//! the admin resource type to fail fast, then the owning gear's provider asks again as
//! the PEP of its data (product-administration.md §3.2).

use toolkit_canonical_errors::CanonicalError;
use toolkit_security::SecurityContext;
use uuid::Uuid;

use crate::models::{
    AdminItem, AdminPage, AdminQuery, AdminRegistry, AdminUpdate, AdminUpdateOutcome, AuditPage,
    AuditQuery, PlatformOverview,
};

/// Product Admin: registry, search, audited edits, overview, audit.
#[toolkit::contract(gear = "product-admin", version = "v1")]
pub trait ProductAdminApi: Send + Sync {
    /// The admin resource registry. PEP: registry `describe`.
    ///
    /// # Errors
    /// `PermissionDenied`, `Unimplemented`.
    #[idempotency(SafeRead)]
    async fn list_resource_types(
        &self,
        ctx: SecurityContext,
    ) -> Result<AdminRegistry, CanonicalError>;

    /// Searches resources of one admin type. PEP: `list` on that type.
    ///
    /// # Errors
    /// `InvalidArgument` for a type outside `gts.vh.votehub.admin.*`, `PermissionDenied`,
    /// `Unimplemented`.
    #[idempotency(SafeRead)]
    async fn search_resources(
        &self,
        ctx: SecurityContext,
        type_id: String,
        query: AdminQuery,
    ) -> Result<AdminPage, CanonicalError>;

    /// Reads one resource. PEP: `get` on its type.
    ///
    /// # Errors
    /// `InvalidArgument`, `NotFound`, `PermissionDenied`, `Unimplemented`.
    #[idempotency(SafeRead)]
    async fn get_resource(
        &self,
        ctx: SecurityContext,
        type_id: String,
        id: Uuid,
    ) -> Result<AdminItem, CanonicalError>;

    /// Changes a resource with a reason; audited. PEP: `update` on its type.
    ///
    /// # Errors
    /// `InvalidArgument` (type, fields, reason), `Aborted` (stale version),
    /// `PermissionDenied`, `Unimplemented`.
    #[idempotency(IdempotentWrite)]
    async fn update_resource(
        &self,
        ctx: SecurityContext,
        type_id: String,
        id: Uuid,
        update: AdminUpdate,
    ) -> Result<AdminUpdateOutcome, CanonicalError>;

    /// Platform-wide figures. PEP: overview `get`.
    ///
    /// # Errors
    /// `PermissionDenied`, `Unimplemented`.
    #[idempotency(SafeRead)]
    async fn get_platform_overview(
        &self,
        ctx: SecurityContext,
    ) -> Result<PlatformOverview, CanonicalError>;

    /// The product-admin audit. PEP: audit record `list`.
    ///
    /// # Errors
    /// `PermissionDenied`, `Unimplemented`.
    #[idempotency(SafeRead)]
    async fn list_audit(
        &self,
        ctx: SecurityContext,
        query: AuditQuery,
    ) -> Result<AuditPage, CanonicalError>;
}
