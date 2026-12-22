//! `SeaORM` entity of `vh_access_role_assignments`.

use chrono::{DateTime, Utc};
use sea_orm::entity::prelude::*;
use toolkit_db::secure::Scopable;
use uuid::Uuid;

/// One role held by one principal at one tenant.
#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, Scopable)]
#[sea_orm(table_name = "vh_access_role_assignments")]
#[secure(tenant_col = "owner_tenant_id", resource_col = "id", no_owner, no_type)]
pub struct Model {
    /// Assignment id.
    #[sea_orm(primary_key, auto_increment = false)]
    pub id: Uuid,
    /// Tenant the role is assigned at.
    pub owner_tenant_id: Uuid,
    /// Role name.
    pub role: String,
    /// `user` or `group`.
    pub principal_kind: String,
    /// User or group id.
    pub principal_id: Uuid,
    /// Election collection the role is limited to.
    pub collection_id: Option<Uuid>,
    /// User who assigned it.
    pub assigned_by: Uuid,
    /// When.
    pub assigned_at: DateTime<Utc>,
}

/// No relations: tenants, users and groups live in platform gears.
#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
