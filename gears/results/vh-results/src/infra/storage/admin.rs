//! Results as product administrators see them (docs/arch/product-administration.md §2.2):
//! turnout, quorum and how far the counting is. The tallies are the organization's.

use std::sync::Arc;

use async_trait::async_trait;
use chrono::{NaiveDate, NaiveTime};
use sea_orm::{ColumnTrait, Condition, EntityTrait};
use serde_json::json;
use toolkit_canonical_errors::CanonicalError;
use toolkit_db::odata::FieldMap;
use toolkit_db::secure::SecureEntityExt;
use toolkit_db::{DBProvider, DbError};
use toolkit_odata::filter::FieldKind;
use toolkit_security::AccessScope;
use uuid::Uuid;
use vh_gear_support::admin::{AdminView, FigureSource, Seen};
use vh_gear_support::rows::{Listing, matching, page};
use vh_product_admin_sdk::models::{AdminFigures, AdminItem, AdminPage, AdminQuery, DayCount};

use super::entity::figures::{Column, Entity, Model};
use super::store::SqlResultsStore;
use crate::domain::ports::ResultsStore;
use crate::gts::ADMIN_RESULT;

/// The view of the results.
pub struct AdminResults {
    /// The gear's database.
    pub db: Arc<DBProvider<DbError>>,
    /// Counts the ballots of a day.
    pub store: SqlResultsStore,
}

fn failed(err: &dyn std::fmt::Display) -> CanonicalError {
    CanonicalError::internal(format!("results for product administrators: {err}")).create()
}

fn listing() -> Listing<'static, Entity> {
    Listing {
        fields: FieldMap::<Entity>::new()
            .insert_with_extractor("id", Column::ElectionId, FieldKind::Uuid, |m| {
                m.election_id.to_string()
            })
            .insert("owner_tenant_id", Column::OwnerTenantId, FieldKind::Uuid)
            .insert("released_at", Column::ReleasedAt, FieldKind::DateTimeUtc)
            .insert_with_extractor(
                "updated_at",
                Column::UpdatedAt,
                FieldKind::DateTimeUtc,
                |m| m.updated_at.to_rfc3339(),
            ),
        order: "updated_at desc",
    }
}

/// How far the counting is.
fn stage(row: &Model) -> &'static str {
    match (row.phase.as_str(), row.matched) {
        ("open", _) => "open",
        ("released", _) => "released",
        (_, None) => "counting",
        (_, Some(true)) => "reconciled",
        (_, Some(false)) => "mismatched",
    }
}

fn item(row: &Model) -> AdminItem {
    // Tenths of a percent, rounded down.
    let tenths = (row.participated * 1000).checked_div(row.eligible);
    let turnout = tenths
        .and_then(|tenths| i32::try_from(tenths).ok())
        .map(|tenths| f64::from(tenths) / 10.0);
    let data = json!({
        "election_id": row.election_id,
        "stage": stage(row),
        "eligible": row.eligible,
        "participated": row.participated,
        "turnout_percent": turnout,
        "quorum_met": row.participated >= row.quorum_votes,
        "ballots": row.ballots,
        "counted": row.counted,
        "closed_at": row.closed_at,
        "reconciled_at": row.reconciled_at,
        "released_at": row.released_at,
        "updated_at": row.updated_at,
    });
    ADMIN_RESULT.item(row.election_id, row.owner_tenant_id, row.revision, data)
}

#[async_trait]
impl AdminView for AdminResults {
    async fn list(
        &self,
        scope: &AccessScope,
        query: &AdminQuery,
    ) -> Result<AdminPage, CanonicalError> {
        let ids = [Column::ElectionId, Column::OwnerTenantId];
        let only = matching(query.q.as_deref(), &[], &ids);
        let conn = self.db.conn().map_err(|e| failed(&e))?;
        let (rows, next_cursor) = page(&conn, scope, only, query.into(), &listing()).await?;
        Ok(AdminPage {
            items: rows.iter().map(item).collect(),
            next_cursor,
        })
    }

    async fn get(&self, scope: &AccessScope, id: Uuid) -> Result<Option<Seen>, CanonicalError> {
        let conn = self.db.conn().map_err(|e| failed(&e))?;
        let row = Entity::find()
            .secure()
            .scope_with(scope)
            .filter(Condition::all().add(Column::ElectionId.eq(id)))
            .one(&conn)
            .await
            .map_err(|e| failed(&e))?;
        Ok(row.map(|row| Seen {
            item: item(&row),
            last_edit: None,
        }))
    }
}

#[async_trait]
impl FigureSource for AdminResults {
    async fn figures(
        &self,
        scope: &AccessScope,
        since: NaiveDate,
    ) -> Result<AdminFigures, CanonicalError> {
        let days = self
            .store
            .ballots_per_day(scope, since.and_time(NaiveTime::MIN).and_utc())
            .await?;
        Ok(AdminFigures {
            ballots_per_day: days
                .into_iter()
                .map(|(day, count)| DayCount { day, count })
                .collect(),
            ..AdminFigures::default()
        })
    }
}

#[cfg(test)]
#[path = "admin_tests.rs"]
mod admin_tests;
