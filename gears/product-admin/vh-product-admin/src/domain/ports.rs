//! What Product Admin needs from around it.

use std::sync::Arc;

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use serde_json::Value;
use toolkit_canonical_errors::CanonicalError;
use toolkit_macros::domain_model;
use toolkit_security::{AccessScope, SecurityContext};
use uuid::Uuid;
use vh_product_admin_sdk::AdminResourcesV1;
use vh_product_admin_sdk::models::{AuditOutcome, AuditPage, AuditQuery, AuditRecord, FieldChange};

/// A change as the audit keeps it: what is shown, and what sending it again takes.
#[domain_model]
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    /// What is shown; its id is the idempotency key of the change.
    pub record: AuditRecord,
    /// The patch.
    pub patch: Value,
    /// The version it was made against.
    pub version: u64,
}

/// How a change ended.
#[domain_model]
#[derive(Debug, Clone, PartialEq)]
pub struct Settled {
    /// Never [`AuditOutcome::Pending`].
    pub outcome: AuditOutcome,
    /// What it changed, when it did.
    pub changes: Vec<FieldChange>,
    /// Why it was refused, when it was.
    pub error: Option<String>,
}

/// The audit. Records are added and settled once, never changed otherwise or deleted.
#[async_trait]
pub trait AuditStore: Send + Sync {
    /// Adds a pending change; `false` when its id is taken.
    async fn insert(&self, scope: &AccessScope, entry: &Entry) -> Result<bool, CanonicalError>;

    /// One change.
    async fn find(&self, scope: &AccessScope, id: Uuid) -> Result<Option<Entry>, CanonicalError>;

    /// Changes of one resource without an outcome, oldest first.
    async fn pending_of(
        &self,
        scope: &AccessScope,
        target_type: &str,
        target_id: Uuid,
    ) -> Result<Vec<Entry>, CanonicalError>;

    /// Changes from before `at` without an outcome, oldest first; not necessarily all.
    async fn pending_before(
        &self,
        scope: &AccessScope,
        at: DateTime<Utc>,
    ) -> Result<Vec<Entry>, CanonicalError>;

    /// Records the outcome of a pending change; the first one stays.
    async fn settle(
        &self,
        scope: &AccessScope,
        id: Uuid,
        settled: &Settled,
    ) -> Result<(), CanonicalError>;

    /// One page of the audit, newest first.
    async fn list(
        &self,
        scope: &AccessScope,
        query: &AuditQuery,
    ) -> Result<AuditPage, CanonicalError>;
}

/// The providers of the gears.
#[async_trait]
pub trait Providers: Send + Sync {
    /// Those of the running gears.
    async fn all(&self) -> Result<Vec<Arc<dyn AdminResourcesV1>>, CanonicalError>;
}

/// A tenant below the root.
#[domain_model]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tenant {
    /// The tenant.
    pub id: Uuid,
    /// Whether it is directly below the root, as organizations are.
    pub is_organization: bool,
    /// When it was created.
    pub created_at: DateTime<Utc>,
}

/// The tenants and users of the platform.
#[async_trait]
pub trait Directory: Send + Sync {
    /// Every tenant below `root` that is not deleted.
    async fn tenants(
        &self,
        ctx: &SecurityContext,
        root: Uuid,
    ) -> Result<Vec<Tenant>, CanonicalError>;

    /// How many users the tenants have together.
    async fn users(&self, ctx: &SecurityContext, tenants: &[Uuid]) -> Result<u64, CanonicalError>;
}
