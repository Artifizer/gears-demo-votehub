//! Models of the Product Admin contracts (docs/arch/product-administration.md §3).
//!
//! Field names are the JSON names; timestamps are RFC 3339 UTC. An item's `data` is valid
//! against its admin resource type's JSON schema in Types Registry.

use std::collections::BTreeMap;

use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use utoipa::ToSchema;
use uuid::Uuid;

/// How the generated panel treats a field.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "independent flags of product-administration.md §3.1, one JSON field each"
)]
pub struct AdminField {
    /// Field name in `data`.
    pub name: String,
    /// Not editable, even by `product_admin`.
    pub read_only: bool,
    /// Searched by `q`.
    pub searchable: bool,
    /// Usable in `$filter`.
    pub filterable: bool,
    /// Shown as a list column.
    pub list_column: bool,
}

/// An admin resource type a gear contributes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct AdminResourceType {
    /// GTS type id (`gts.vh.votehub.admin.*`); its JSON schema is in Types Registry.
    pub type_id: String,
    /// Display name.
    pub display_name: String,
    /// Gear that owns it.
    pub gear: String,
    /// Field behaviour.
    pub fields: Vec<AdminField>,
    /// Supported actions (`list`, `get`, `update`).
    pub actions: Vec<String>,
}

/// The registry: every provider's admin resource types.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct AdminRegistry {
    /// Types, grouped by gear.
    pub types: Vec<AdminResourceType>,
}

/// Search of admin resources (`q` free text, `OData` `$filter` / `$orderby`, cursor).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, toolkit::QueryParams)]
pub struct AdminQuery {
    /// Free text over the `searchable` fields.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub q: Option<String>,
    /// `OData` filter over the `filterable` fields.
    #[serde(rename = "$filter", default, skip_serializing_if = "Option::is_none")]
    pub filter: Option<String>,
    /// `OData` order.
    #[serde(rename = "$orderby", default, skip_serializing_if = "Option::is_none")]
    pub orderby: Option<String>,
    /// Page size.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<u64>,
    /// `next_cursor` of the previous page.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cursor: Option<String>,
}

/// One admin resource.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct AdminItem {
    /// Resource id.
    pub id: Uuid,
    /// Admin resource type id.
    pub type_id: String,
    /// Tenant that owns the resource.
    pub owner_tenant_id: Uuid,
    /// Version for optimistic concurrency.
    pub version: u64,
    /// The projection, valid against the type's schema.
    pub data: Value,
}

/// One page of admin resources.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct AdminPage {
    /// Items of this page.
    pub items: Vec<AdminItem>,
    /// Cursor of the next page.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_cursor: Option<String>,
}

/// An audited change by a product administrator.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct AdminUpdate {
    /// JSON merge patch of editable fields only.
    pub patch: Value,
    /// Why (10–500 characters), stored in the audit.
    pub reason: String,
    /// The version the change was made against.
    pub version: u64,
    /// Chosen by the caller, once per change; it becomes the id of the audit record.
    pub idempotency_key: Uuid,
}

/// A changed field.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct FieldChange {
    /// Field name.
    pub field: String,
    /// Value before.
    pub before: Value,
    /// Value after.
    pub after: Value,
}

/// Result of an update: the item and what changed.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct AdminUpdateOutcome {
    /// The item after the change.
    pub item: AdminItem,
    /// Changed fields.
    pub changes: Vec<FieldChange>,
}

/// How many on one day.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct DayCount {
    /// The day (UTC).
    pub day: NaiveDate,
    /// How many.
    pub count: u64,
}

/// What one gear adds to the platform-wide figures; a gear fills in what it knows.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct AdminFigures {
    /// Elections scheduled or open.
    #[serde(default)]
    pub active_elections: u64,
    /// All elections.
    #[serde(default)]
    pub total_elections: u64,
    /// Ballots per day since the asked day; days without a ballot may be left out.
    #[serde(default)]
    pub ballots_per_day: Vec<DayCount>,
    /// Accounts per plan id.
    #[serde(default)]
    pub accounts_per_plan: BTreeMap<String, u64>,
}

/// Platform-wide figures (VH-SA-001). The days are the last 30, today included.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct PlatformOverview {
    /// Organizations.
    pub organizations: u64,
    /// Tenants below the organizations.
    pub departments: u64,
    /// Users, the platform's own included.
    pub users: u64,
    /// Elections scheduled or open.
    pub active_elections: u64,
    /// All elections.
    pub total_elections: u64,
    /// Ballots cast per day.
    pub ballots_per_day: Vec<DayCount>,
    /// Organizations created per day.
    pub signups_per_day: Vec<DayCount>,
    /// Accounts per plan id.
    pub accounts_per_plan: BTreeMap<String, u64>,
}

/// Outcome of an audited change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum AuditOutcome {
    /// Written before calling the gear.
    Pending,
    /// The gear applied the change.
    Applied,
    /// The gear refused it.
    Rejected,
}

/// A product-admin audit record (product-administration.md §3.4).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct AuditRecord {
    /// Record id (`UUIDv7`).
    pub id: Uuid,
    /// When.
    pub at: DateTime<Utc>,
    /// Who (subject id).
    pub actor_id: Uuid,
    /// What was done: `update`.
    pub action: String,
    /// Admin resource type changed.
    pub target_type: String,
    /// Resource changed.
    pub target_id: Uuid,
    /// Its title or name at the time, where it has one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_label: Option<String>,
    /// Its owner tenant.
    pub owner_tenant_id: Uuid,
    /// Before/after of the changed fields.
    pub changes: Vec<FieldChange>,
    /// The mandatory reason.
    pub reason: String,
    /// Outcome.
    pub outcome: AuditOutcome,
    /// Why the gear refused the change.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

/// One page of audit records.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct AuditPage {
    /// Records of this page.
    pub items: Vec<AuditRecord>,
    /// Cursor of the next page.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_cursor: Option<String>,
}

/// Query of the audit (`OData` `$filter` over actor, tenant, type and time).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, toolkit::QueryParams)]
pub struct AuditQuery {
    /// `OData` filter, for example `target_type eq 'gts.vh.votehub.admin.election.v1~'`.
    #[serde(rename = "$filter", default, skip_serializing_if = "Option::is_none")]
    pub filter: Option<String>,
    /// Page size.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<u64>,
    /// `next_cursor` of the previous page.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cursor: Option<String>,
}

// `OperationBuilder` accepts only DTOs marked as API DTOs; the derives above do the
// work, these are tag traits.
mod api_dto_markers {
    use toolkit::api::api_dto::{RequestApiDto, ResponseApiDto};

    use super::{
        AdminItem, AdminPage, AdminQuery, AdminRegistry, AdminUpdate, AdminUpdateOutcome,
        AuditPage, AuditQuery, PlatformOverview,
    };

    impl RequestApiDto for AdminQuery {}
    impl RequestApiDto for AdminUpdate {}
    impl RequestApiDto for AuditQuery {}
    impl ResponseApiDto for AdminRegistry {}
    impl ResponseApiDto for AdminPage {}
    impl ResponseApiDto for AdminItem {}
    impl ResponseApiDto for AdminUpdateOutcome {}
    impl ResponseApiDto for PlatformOverview {}
    impl ResponseApiDto for AuditPage {}
}
