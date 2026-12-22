//! Account plans as product administrators see and change them
//! (docs/arch/product-administration.md §2.2).

use std::sync::Arc;

use async_trait::async_trait;
use chrono::{NaiveDate, Utc};
use sea_orm::sea_query::{Expr, ExprTrait};
use sea_orm::{ColumnTrait, Condition, EntityTrait, FromQueryResult, QuerySelect};
use serde_json::{Map, Value, json};
use toolkit_canonical_errors::CanonicalError;
use toolkit_db::odata::FieldMap;
use toolkit_db::secure::SecureEntityExt;
use toolkit_db::{DBProvider, DbError};
use toolkit_odata::filter::FieldKind;
use toolkit_security::AccessScope;
use uuid::Uuid;
use vh_gear_support::admin::{AdminView, Edit, FigureSource, Seen, value};
use vh_gear_support::rows::{Listing, matching, page};
use vh_licensing_sdk::models::PlanId;
use vh_product_admin_sdk::AdminResourceError;
use vh_product_admin_sdk::models::{AdminFigures, AdminItem, AdminPage, AdminQuery};

use super::entity::{Column, Entity, Model};
use super::repo::{overrides_json, plan_name, to_model};
use crate::domain::LicensingService;
use crate::domain::ports::{AccountPlan, Overrides};
use crate::gts::ADMIN_ACCOUNT_PLAN;

/// The view of the account plans.
pub struct AdminPlans {
    /// The gear's database.
    pub db: Arc<DBProvider<DbError>>,
    /// Knows the catalog and applies the edits.
    pub service: Arc<LicensingService>,
}

fn failed(err: &dyn std::fmt::Display) -> CanonicalError {
    CanonicalError::internal(format!("plans for product administrators: {err}")).create()
}

fn listing() -> Listing<'static, Entity> {
    Listing {
        fields: FieldMap::<Entity>::new()
            .insert_with_extractor("id", Column::OwnerTenantId, FieldKind::Uuid, |m| {
                m.owner_tenant_id.to_string()
            })
            .insert("owner_tenant_id", Column::OwnerTenantId, FieldKind::Uuid)
            .insert_with_extractor("plan_id", Column::Plan, FieldKind::String, |m| {
                m.plan.clone()
            })
            .insert_with_extractor(
                "changed_at",
                Column::AssignedAt,
                FieldKind::DateTimeUtc,
                |m| m.assigned_at.to_rfc3339(),
            ),
        order: "changed_at desc",
    }
}

impl AdminPlans {
    async fn item(&self, held: &AccountPlan) -> Result<AdminItem, CanonicalError> {
        let license = self
            .service
            .describe(held.account_id, Some(held.clone()))
            .await?;
        let data = json!({
            "plan_id": plan_name(held.plan),
            "overrides": overrides_json(held.overrides).map_err(|e| failed(&e))?,
            "voters_per_election": license.limits.voters_per_election,
            "active_elections": license.limits.active_elections,
            "secret_ballots": license.limits.secret_ballots,
            "active_elections_used": license.usage.active_elections,
            "changed_at": held.assigned_at,
        });
        let id = held.account_id;
        Ok(ADMIN_ACCOUNT_PLAN.item(id, id, held.revision, data))
    }

    async fn held(
        &self,
        scope: &AccessScope,
        id: Uuid,
    ) -> Result<Option<AccountPlan>, CanonicalError> {
        let conn = self.db.conn().map_err(|e| failed(&e))?;
        let row: Option<Model> = Entity::find()
            .secure()
            .scope_with(scope)
            .filter(Condition::all().add(Column::OwnerTenantId.eq(id)))
            .one(&conn)
            .await
            .map_err(|e| failed(&e))?;
        row.as_ref()
            .map(to_model)
            .transpose()
            .map_err(|e| failed(&e))
    }
}

/// The overrides after a JSON merge patch: `null` gives a limit back to the plan.
fn patched(held: Overrides, patch: &Map<String, Value>) -> Result<Overrides, CanonicalError> {
    let mut overrides = held;
    for name in patch.keys() {
        match name.as_str() {
            "voters_per_election" => {
                overrides.voters_per_election = value(patch, name)?.flatten();
            }
            "active_elections" => overrides.active_elections = value(patch, name)?.flatten(),
            "secret_ballots" => overrides.secret_ballots = value(patch, name)?.flatten(),
            other => {
                return Err(AdminResourceError::invalid_argument()
                    .with_field_violation(
                        "overrides",
                        format!("{other} is not a limit"),
                        "UNKNOWN_LIMIT",
                    )
                    .create());
            }
        }
    }
    Ok(overrides)
}

#[async_trait]
impl AdminView for AdminPlans {
    async fn list(
        &self,
        scope: &AccessScope,
        query: &AdminQuery,
    ) -> Result<AdminPage, CanonicalError> {
        let conn = self.db.conn().map_err(|e| failed(&e))?;
        let only = matching(
            query.q.as_deref(),
            &[Column::Plan],
            &[Column::OwnerTenantId],
        );
        let (rows, next_cursor) = page(&conn, scope, only, query.into(), &listing()).await?;
        let mut items = Vec::with_capacity(rows.len());
        for row in &rows {
            items.push(self.item(&to_model(row).map_err(|e| failed(&e))?).await?);
        }
        Ok(AdminPage { items, next_cursor })
    }

    async fn get(&self, scope: &AccessScope, id: Uuid) -> Result<Option<Seen>, CanonicalError> {
        let Some(held) = self.held(scope, id).await? else {
            return Ok(None);
        };
        Ok(Some(Seen {
            item: self.item(&held).await?,
            last_edit: held.last_admin_edit,
        }))
    }

    async fn update(&self, edit: Edit<'_>) -> Result<AdminItem, CanonicalError> {
        let vanished = || failed(&"the plan vanished");
        let mut held = self.held(edit.scope, edit.id).await?.ok_or_else(vanished)?;
        if let Some(plan) = value::<PlanId>(edit.fields, "plan_id")? {
            held.plan = plan;
        }
        if let Some(patch) = value::<Map<String, Value>>(edit.fields, "overrides")? {
            held.overrides = patched(held.overrides, &patch)?;
        }
        held.revision = edit.revision;
        held.last_admin_edit = Some(edit.key);
        held.assigned_by = edit.ctx.subject_id();
        held.assigned_at = Utc::now();
        self.service
            .replace_as_product_admin(edit.scope, &held)
            .await?;
        let seen = self.get(edit.scope, edit.id).await?;
        seen.map(|seen| seen.item).ok_or_else(vanished)
    }
}

#[derive(FromQueryResult)]
struct OnPlan {
    plan: String,
    accounts: i64,
}

#[async_trait]
impl FigureSource for AdminPlans {
    async fn figures(
        &self,
        scope: &AccessScope,
        _since: NaiveDate,
    ) -> Result<AdminFigures, CanonicalError> {
        let conn = self.db.conn().map_err(|e| failed(&e))?;
        let rows: Vec<OnPlan> = Entity::find()
            .secure()
            .scope_with(scope)
            .project_all(&conn, |select| {
                select
                    .select_only()
                    .column(Column::Plan)
                    .column_as(Expr::col(Column::OwnerTenantId).count(), "accounts")
                    .group_by(Column::Plan)
                    .into_model()
            })
            .await
            .map_err(|e| failed(&e))?;
        Ok(AdminFigures {
            accounts_per_plan: rows
                .into_iter()
                .map(|row| (row.plan, u64::try_from(row.accounts).unwrap_or_default()))
                .collect(),
            ..AdminFigures::default()
        })
    }
}

#[cfg(test)]
#[path = "admin_tests.rs"]
mod admin_tests;
