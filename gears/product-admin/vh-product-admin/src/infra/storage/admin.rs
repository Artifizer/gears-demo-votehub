//! The audit as an admin resource type, next to those of the other gears.

use async_trait::async_trait;
use sea_orm::{ColumnTrait, Condition, EntityTrait};
use serde_json::json;
use toolkit_canonical_errors::CanonicalError;
use toolkit_db::secure::SecureEntityExt;
use toolkit_security::AccessScope;
use uuid::Uuid;
use vh_gear_support::admin::{AdminView, Seen};
use vh_gear_support::rows::{matching, page};
use vh_product_admin_sdk::models::{AdminItem, AdminPage, AdminQuery};

use super::audit::{SqlAuditStore, failed, listing, record};
use super::entity::{Column as C, Entity, Model};
use crate::gts::ADMIN_AUDIT_RECORD;

/// The view of the audit.
pub struct AdminAudit(pub SqlAuditStore);

fn item(row: &Model) -> Result<AdminItem, CanonicalError> {
    let record = record(row)?;
    let data = json!({
        "at": record.at,
        "actor_id": record.actor_id,
        "action": record.action,
        "target_type": record.target_type,
        "target_id": record.target_id,
        "target_label": record.target_label,
        "changes": record.changes,
        "reason": record.reason,
        "outcome": record.outcome,
        "error": record.error,
    });
    Ok(ADMIN_AUDIT_RECORD.item(record.id, record.owner_tenant_id, 0, data))
}

#[async_trait]
impl AdminView for AdminAudit {
    async fn list(
        &self,
        scope: &AccessScope,
        query: &AdminQuery,
    ) -> Result<AdminPage, CanonicalError> {
        let only = matching(
            query.q.as_deref(),
            &[C::TargetLabel, C::Reason],
            &[C::Id, C::OwnerTenantId, C::ActorId, C::TargetId],
        );
        let conn = self.0.0.conn().map_err(|e| failed(&e))?;
        let (rows, next_cursor) = page(&conn, scope, only, query.into(), &listing()).await?;
        Ok(AdminPage {
            items: rows.iter().map(item).collect::<Result<_, _>>()?,
            next_cursor,
        })
    }

    async fn get(&self, scope: &AccessScope, id: Uuid) -> Result<Option<Seen>, CanonicalError> {
        let conn = self.0.0.conn().map_err(|e| failed(&e))?;
        let row = Entity::find()
            .secure()
            .scope_with(scope)
            .filter(Condition::all().add(C::Id.eq(id)))
            .one(&conn)
            .await
            .map_err(|e| failed(&e))?;
        row.map(|row| {
            Ok(Seen {
                item: item(&row)?,
                last_edit: None,
            })
        })
        .transpose()
    }
}
