//! `AdminResourcesV1`: what each VoteHub gear offers Product Admin
//! (docs/arch/product-administration.md §3.1).
//!
//! The provider is the PEP for its own data: every method asks the PDP with the admin
//! resource type and the action, never the tenant resource type. A patch touching a
//! read-only or unknown field is `InvalidArgument`; a stale version is `Aborted`.

use async_trait::async_trait;
use chrono::NaiveDate;
use toolkit_canonical_errors::CanonicalError;
use toolkit_security::SecurityContext;
use uuid::Uuid;

use crate::models::{
    AdminFigures, AdminItem, AdminPage, AdminQuery, AdminResourceType, AdminUpdate,
    AdminUpdateOutcome,
};

/// Admin resources of one gear.
#[async_trait]
pub trait AdminResourcesV1: Send + Sync {
    /// The gear's admin resource types.
    ///
    /// # Errors
    /// `PermissionDenied`.
    async fn describe(
        &self,
        ctx: &SecurityContext,
    ) -> Result<Vec<AdminResourceType>, CanonicalError>;

    /// Lists or searches resources of `type_id`. PEP: `list` (empty scope tolerated).
    ///
    /// # Errors
    /// `NotFound` for a type the gear does not own, `InvalidArgument`, `PermissionDenied`.
    async fn list(
        &self,
        ctx: &SecurityContext,
        type_id: &str,
        query: AdminQuery,
    ) -> Result<AdminPage, CanonicalError>;

    /// Reads one resource. PEP: `get`.
    ///
    /// # Errors
    /// `NotFound`, `PermissionDenied`.
    async fn get(
        &self,
        ctx: &SecurityContext,
        type_id: &str,
        id: Uuid,
    ) -> Result<AdminItem, CanonicalError>;

    /// Changes editable fields with the gear's own validation. PEP: `update`.
    ///
    /// # Errors
    /// `NotFound`, `InvalidArgument`, `Aborted` (stale version), `PermissionDenied`.
    async fn update(
        &self,
        ctx: &SecurityContext,
        type_id: &str,
        id: Uuid,
        update: AdminUpdate,
    ) -> Result<AdminUpdateOutcome, CanonicalError>;

    /// What the gear adds to the platform-wide figures; days are counted from `since`.
    /// PEP: overview `get`.
    ///
    /// # Errors
    /// `PermissionDenied`, `Internal`.
    async fn figures(
        &self,
        ctx: &SecurityContext,
        since: NaiveDate,
    ) -> Result<AdminFigures, CanonicalError>;
}
