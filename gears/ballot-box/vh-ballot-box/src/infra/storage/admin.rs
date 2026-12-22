//! How many ballots each election has, as product administrators see it
//! (docs/arch/product-administration.md §2.2): counts, never who voted or what.

use std::sync::Arc;

use async_trait::async_trait;
use sea_orm::{ColumnTrait, Condition, EntityTrait};
use serde_json::json;
use toolkit_canonical_errors::CanonicalError;
use toolkit_db::odata::FieldMap;
use toolkit_db::secure::SecureEntityExt;
use toolkit_db::{DBProvider, DbError};
use toolkit_odata::filter::FieldKind;
use toolkit_security::AccessScope;
use uuid::Uuid;
use vh_gear_support::admin::{AdminView, Seen};
use vh_gear_support::rows::{Listing, matching, page};
use vh_product_admin_sdk::models::{AdminItem, AdminPage, AdminQuery};

use super::entity::voter_counter::{Column, Entity, Model};
use crate::gts::ADMIN_BALLOT_COUNTER;

/// The view of the ballot counters.
pub struct AdminCounters(pub Arc<DBProvider<DbError>>);

fn failed(err: &dyn std::fmt::Display) -> CanonicalError {
    CanonicalError::internal(format!("ballot counters for product administrators: {err}")).create()
}

fn listing() -> Listing<'static, Entity> {
    Listing {
        fields: FieldMap::<Entity>::new()
            .insert_with_extractor("id", Column::ElectionId, FieldKind::Uuid, |m| {
                m.election_id.to_string()
            })
            .insert("owner_tenant_id", Column::OwnerTenantId, FieldKind::Uuid)
            .insert_with_extractor("accepted", Column::Accepted, FieldKind::I64, |m| {
                m.accepted.to_string()
            }),
        order: "accepted desc",
    }
}

fn item(row: &Model) -> AdminItem {
    let data = json!({
        "election_id": row.election_id,
        "accepted": row.accepted,
        "voter_limit": row.voter_limit,
    });
    ADMIN_BALLOT_COUNTER.item(row.election_id, row.owner_tenant_id, 0, data)
}

#[async_trait]
impl AdminView for AdminCounters {
    async fn list(
        &self,
        scope: &AccessScope,
        query: &AdminQuery,
    ) -> Result<AdminPage, CanonicalError> {
        let ids = [Column::ElectionId, Column::OwnerTenantId];
        let only = matching(query.q.as_deref(), &[], &ids);
        let conn = self.0.conn().map_err(|e| failed(&e))?;
        let (rows, next_cursor) = page(&conn, scope, only, query.into(), &listing()).await?;
        Ok(AdminPage {
            items: rows.iter().map(item).collect(),
            next_cursor,
        })
    }

    async fn get(&self, scope: &AccessScope, id: Uuid) -> Result<Option<Seen>, CanonicalError> {
        let conn = self.0.conn().map_err(|e| failed(&e))?;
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

#[cfg(test)]
#[path = "admin_tests.rs"]
mod admin_tests;
