//! `SeaORM` entity of `vh_licensing_account_plans`.

use chrono::{DateTime, Utc};
use sea_orm::entity::prelude::*;
use toolkit_db::secure::Scopable;
use uuid::Uuid;

/// The plan of one account.
#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, Scopable)]
#[sea_orm(table_name = "vh_licensing_account_plans")]
#[secure(
    tenant_col = "owner_tenant_id",
    resource_col = "owner_tenant_id",
    no_owner,
    no_type
)]
pub struct Model {
    /// The account's tenant.
    #[sea_orm(primary_key, auto_increment = false)]
    pub owner_tenant_id: Uuid,
    /// Plan id.
    pub plan: String,
    /// Overrides as a JSON object.
    pub overrides: String,
    /// User or service that assigned the plan.
    pub assigned_by: Uuid,
    /// When.
    pub assigned_at: DateTime<Utc>,
    /// Counts the changes.
    pub revision: i64,
    /// Key of the last edit by a product administrator.
    pub last_admin_edit: Option<Uuid>,
}

/// No relations: accounts are platform tenants.
#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
