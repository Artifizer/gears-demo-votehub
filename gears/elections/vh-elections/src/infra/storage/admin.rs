//! Elections as product administrators see them (docs/arch/product-administration.md
//! §2.2): metadata and counts, never questions, voters or choices.

use std::sync::Arc;

use async_trait::async_trait;
use chrono::NaiveDate;
use sea_orm::{ColumnTrait, Condition, EntityTrait};
use serde_json::json;
use toolkit_canonical_errors::CanonicalError;
use toolkit_db::secure::SecureEntityExt;
use toolkit_db::{DBProvider, DbError};
use toolkit_security::AccessScope;
use uuid::Uuid;
use vh_elections_sdk::models::{ElectionPatch, ElectionStatus};
use vh_gear_support::admin::{AdminView, Edit, FigureSource, Seen, value};
use vh_gear_support::rows::{matching, page};
use vh_product_admin_sdk::models::{AdminFigures, AdminItem, AdminPage, AdminQuery};

use super::entity::election::{Column, Entity, Model};
use super::store::listing;
use crate::domain::{ElectionService, rules};
use crate::gts::ADMIN_ELECTION;

/// The view of the elections.
pub struct AdminElections {
    /// The gear's database.
    pub db: Arc<DBProvider<DbError>>,
    /// Applies the edits.
    pub service: Arc<ElectionService>,
}

fn failed(err: &dyn std::fmt::Display) -> CanonicalError {
    CanonicalError::internal(format!("elections for product administrators: {err}")).create()
}

fn item(row: &Model) -> AdminItem {
    let data = json!({
        "title": row.title,
        "description": row.description,
        "kind": row.kind,
        "status": row.status,
        "secrecy": row.secrecy,
        "opens_at": row.opens_at,
        "closes_at": row.closes_at,
        "results_visibility": row.results_visibility,
        "quorum_kind": row.quorum_kind,
        "quorum_value": row.quorum_value,
        "voter_limit": row.voter_limit,
        "eligible_count": row.eligible_count,
        "collection_group_id": row.collection_group_id,
        "released_at": row.released_at,
    });
    ADMIN_ELECTION.item(row.id, row.owner_tenant_id, row.revision, data)
}

#[async_trait]
impl AdminView for AdminElections {
    async fn list(
        &self,
        scope: &AccessScope,
        query: &AdminQuery,
    ) -> Result<AdminPage, CanonicalError> {
        let conn = self.db.conn().map_err(|e| failed(&e))?;
        let ids = [Column::Id, Column::OwnerTenantId];
        let only = matching(query.q.as_deref(), &[Column::Title], &ids);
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
            .filter(Condition::all().add(Column::Id.eq(id)))
            .one(&conn)
            .await
            .map_err(|e| failed(&e))?;
        Ok(row.map(|row| Seen {
            item: item(&row),
            last_edit: row.last_admin_edit,
        }))
    }

    async fn update(&self, edit: Edit<'_>) -> Result<AdminItem, CanonicalError> {
        let patch = ElectionPatch {
            title: value(edit.fields, "title")?,
            description: value(edit.fields, "description")?,
            ..ElectionPatch::default()
        };
        self.service
            .update_as_product_admin(edit.scope, edit.id, patch, edit.revision, edit.key)
            .await?;
        let seen = self.get(edit.scope, edit.id).await?;
        seen.map(|seen| seen.item)
            .ok_or_else(|| failed(&"the election vanished"))
    }
}

#[async_trait]
impl FigureSource for AdminElections {
    async fn figures(
        &self,
        scope: &AccessScope,
        _since: NaiveDate,
    ) -> Result<AdminFigures, CanonicalError> {
        let conn = self.db.conn().map_err(|e| failed(&e))?;
        let elections = || Entity::find().secure().scope_with(scope);
        let active = [ElectionStatus::Scheduled, ElectionStatus::Open].map(rules::name);
        Ok(AdminFigures {
            total_elections: elections().count(&conn).await.map_err(|e| failed(&e))?,
            active_elections: elections()
                .filter(Condition::all().add(Column::Status.is_in(active)))
                .count(&conn)
                .await
                .map_err(|e| failed(&e))?,
            ..AdminFigures::default()
        })
    }
}

#[cfg(test)]
#[path = "admin_tests.rs"]
mod admin_tests;
