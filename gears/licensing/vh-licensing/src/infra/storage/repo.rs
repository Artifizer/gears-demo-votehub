//! [`PlanStore`] on the secure ORM.

use std::sync::Arc;

use async_trait::async_trait;
use chrono::Utc;
use sea_orm::sea_query::Expr;
use sea_orm::{ActiveValue::Set, ColumnTrait, Condition, EntityTrait, QueryFilter};
use serde::Deserialize;
use toolkit_db::secure::{ScopeError, SecureEntityExt, SecureInsertExt, SecureUpdateExt};
use toolkit_db::{DBProvider, DbError};
use toolkit_security::AccessScope;
use uuid::Uuid;
use vh_licensing_sdk::models::PlanId;

use super::entity::{ActiveModel, Column, Entity, Model};
use crate::domain::ports::{AccountPlan, Overrides, PlanStore, PortError};

/// [`Overrides`] as stored: a JSON object without the absent limits.
#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct StoredOverrides {
    voters_per_election: Option<u32>,
    active_elections: Option<u32>,
    secret_ballots: Option<bool>,
}

/// Account plans in the gear's database.
pub struct SqlPlanStore {
    db: Arc<DBProvider<DbError>>,
}

impl SqlPlanStore {
    /// A store on `db`.
    #[must_use]
    pub fn new(db: Arc<DBProvider<DbError>>) -> Self {
        Self { db }
    }

    /// Inserts the account's first plan; `false` when it has one already.
    async fn insert(
        &self,
        scope: &AccessScope,
        account_id: Uuid,
        plan: PlanId,
        assigned_by: Uuid,
    ) -> Result<bool, PortError> {
        let active = ActiveModel {
            owner_tenant_id: Set(account_id),
            plan: Set(plan_name(plan).to_owned()),
            overrides: Set("{}".to_owned()),
            assigned_by: Set(assigned_by),
            assigned_at: Set(Utc::now()),
        };
        let conn = self.db.conn().map_err(|e| failed(&e))?;
        let inserted = Entity::insert(active.clone())
            .secure()
            .scope_with_model(scope, &active)
            .map_err(|e| failed(&e))?
            .exec(&conn)
            .await;
        match inserted {
            Ok(_) => Ok(true),
            Err(ScopeError::Db(err)) if toolkit_db::secure::is_unique_violation(&err) => Ok(false),
            Err(err) => Err(failed(&err)),
        }
    }

    async fn held(&self, scope: &AccessScope, account_id: Uuid) -> Result<AccountPlan, PortError> {
        self.find(scope, account_id)
            .await?
            .ok_or_else(|| PortError(format!("the plan of account {account_id} vanished")))
    }
}

#[async_trait]
impl PlanStore for SqlPlanStore {
    async fn find(
        &self,
        scope: &AccessScope,
        account_id: Uuid,
    ) -> Result<Option<AccountPlan>, PortError> {
        let conn = self.db.conn().map_err(|e| failed(&e))?;
        Entity::find()
            .secure()
            .scope_with(scope)
            .filter(Condition::all().add(Column::OwnerTenantId.eq(account_id)))
            .one(&conn)
            .await
            .map_err(|e| failed(&e))?
            .as_ref()
            .map(to_model)
            .transpose()
    }

    async fn assign(
        &self,
        scope: &AccessScope,
        account_id: Uuid,
        plan: PlanId,
        assigned_by: Uuid,
    ) -> Result<AccountPlan, PortError> {
        if !self.insert(scope, account_id, plan, assigned_by).await? {
            let conn = self.db.conn().map_err(|e| failed(&e))?;
            Entity::update_many()
                .col_expr(Column::Plan, Expr::value(plan_name(plan)))
                .col_expr(Column::AssignedBy, Expr::value(assigned_by))
                .col_expr(Column::AssignedAt, Expr::value(Utc::now()))
                .filter(Condition::all().add(Column::OwnerTenantId.eq(account_id)))
                .secure()
                .scope_with(scope)
                .exec(&conn)
                .await
                .map_err(|e| failed(&e))?;
        }
        self.held(scope, account_id).await
    }

    async fn assign_if_absent(
        &self,
        scope: &AccessScope,
        account_id: Uuid,
        plan: PlanId,
        assigned_by: Uuid,
    ) -> Result<AccountPlan, PortError> {
        self.insert(scope, account_id, plan, assigned_by).await?;
        self.held(scope, account_id).await
    }
}

fn failed(err: &dyn std::fmt::Display) -> PortError {
    PortError(format!("account plan store: {err}"))
}

const fn plan_name(plan: PlanId) -> &'static str {
    match plan {
        PlanId::ShowOfHands => "show_of_hands",
        PlanId::TownHall => "town_hall",
        PlanId::Referendum => "referendum",
    }
}

fn to_model(row: &Model) -> Result<AccountPlan, PortError> {
    let plan = [PlanId::ShowOfHands, PlanId::TownHall, PlanId::Referendum]
        .into_iter()
        .find(|plan| plan_name(*plan) == row.plan)
        .ok_or_else(|| {
            PortError(format!(
                "unknown plan of account {}: {}",
                row.owner_tenant_id, row.plan
            ))
        })?;
    let overrides: StoredOverrides = serde_json::from_str(&row.overrides)
        .map_err(|err| PortError(format!("overrides of {}: {err}", row.owner_tenant_id)))?;
    Ok(AccountPlan {
        account_id: row.owner_tenant_id,
        plan,
        overrides: Overrides {
            voters_per_election: overrides.voters_per_election,
            active_elections: overrides.active_elections,
            secret_ballots: overrides.secret_ballots,
        },
        assigned_by: row.assigned_by,
        assigned_at: row.assigned_at,
    })
}

#[cfg(test)]
#[path = "repo_tests.rs"]
mod repo_tests;
