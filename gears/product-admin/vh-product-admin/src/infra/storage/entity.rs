//! `SeaORM` entity of the audit.

use chrono::{DateTime, Utc};
use sea_orm::entity::prelude::*;
use toolkit_db::secure::Scopable;
use uuid::Uuid;

/// A change; its patch and changed fields are JSON.
#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, Scopable)]
#[sea_orm(table_name = "vh_product_admin_audit")]
#[secure(tenant_col = "owner_tenant_id", resource_col = "id", no_owner, no_type)]
#[allow(
    missing_docs,
    reason = "described in the contract and `crate::domain::ports`"
)]
pub struct Model {
    #[sea_orm(primary_key, auto_increment = false)]
    pub id: Uuid,
    pub owner_tenant_id: Uuid,
    pub at: DateTime<Utc>,
    pub actor_id: Uuid,
    pub action: String,
    pub target_type: String,
    pub target_id: Uuid,
    #[sea_orm(column_type = "Text", nullable)]
    pub target_label: Option<String>,
    #[sea_orm(column_type = "Text")]
    pub patch_json: String,
    pub version: i64,
    #[sea_orm(column_type = "Text")]
    pub changes_json: String,
    #[sea_orm(column_type = "Text")]
    pub reason: String,
    pub outcome: String,
    #[sea_orm(column_type = "Text", nullable)]
    pub error: Option<String>,
    pub settled_at: Option<DateTime<Utc>>,
}

/// No relations.
#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
