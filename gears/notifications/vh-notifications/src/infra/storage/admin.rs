//! Webhooks and deliveries as product administrators see them
//! (docs/arch/product-administration.md §2.2): no body, no secret and no reference to one.

use std::sync::Arc;

use async_trait::async_trait;
use sea_orm::{ColumnTrait, Condition, EntityTrait, Order};
use serde_json::json;
use toolkit_canonical_errors::CanonicalError;
use toolkit_db::secure::SecureEntityExt;
use toolkit_db::{DBProvider, DbError};
use toolkit_security::AccessScope;
use uuid::Uuid;
use vh_gear_support::admin::{AdminView, Edit, Seen, value};
use vh_gear_support::rows::{matching, page};
use vh_product_admin_sdk::models::{AdminItem, AdminPage, AdminQuery};

use super::entity::{delivery, webhook};
use super::mapping;
use super::store::{delivery_listing, webhook_listing};
use crate::domain::NotificationService;
use crate::gts::{ADMIN_DELIVERY, ADMIN_WEBHOOK};

fn failed(err: &dyn std::fmt::Display) -> CanonicalError {
    CanonicalError::internal(format!("webhooks for product administrators: {err}")).create()
}

/// The view of the webhooks.
pub struct AdminWebhooks {
    /// The gear's database.
    pub db: Arc<DBProvider<DbError>>,
    /// Applies the edits.
    pub service: Arc<NotificationService>,
}

impl AdminWebhooks {
    /// The webhook and how its latest delivery stands.
    async fn item(&self, row: webhook::Model) -> Result<AdminItem, CanonicalError> {
        let conn = self.db.conn().map_err(|e| failed(&e))?;
        let latest = delivery::Entity::find()
            .secure()
            .scope_with(&AccessScope::for_tenant(row.owner_tenant_id))
            .filter(Condition::all().add(delivery::Column::WebhookId.eq(row.id)))
            .order_by(delivery::Column::CreatedAt, Order::Desc)
            .limit(1)
            .one(&conn)
            .await
            .map_err(|e| failed(&e))?;
        let revision = row.revision;
        let webhook = mapping::webhook(row)?;
        let data = json!({
            "name": webhook.name,
            "url": webhook.url,
            "event_types": webhook.event_types,
            "enabled": webhook.enabled,
            "last_delivery_status": latest.map(|delivery| delivery.status),
            "created_at": webhook.created_at,
        });
        Ok(ADMIN_WEBHOOK.item(webhook.id, webhook.owner_tenant_id, revision, data))
    }
}

#[async_trait]
impl AdminView for AdminWebhooks {
    async fn list(
        &self,
        scope: &AccessScope,
        query: &AdminQuery,
    ) -> Result<AdminPage, CanonicalError> {
        use webhook::Column as C;
        let only = matching(
            query.q.as_deref(),
            &[C::Name, C::Url],
            &[C::Id, C::OwnerTenantId],
        );
        let conn = self.db.conn().map_err(|e| failed(&e))?;
        let (rows, next_cursor) =
            page(&conn, scope, only, query.into(), &webhook_listing()).await?;
        let mut items = Vec::with_capacity(rows.len());
        for row in rows {
            items.push(self.item(row).await?);
        }
        Ok(AdminPage { items, next_cursor })
    }

    async fn get(&self, scope: &AccessScope, id: Uuid) -> Result<Option<Seen>, CanonicalError> {
        let conn = self.db.conn().map_err(|e| failed(&e))?;
        let row = webhook::Entity::find()
            .secure()
            .scope_with(scope)
            .filter(Condition::all().add(webhook::Column::Id.eq(id)))
            .one(&conn)
            .await
            .map_err(|e| failed(&e))?;
        let Some(row) = row else {
            return Ok(None);
        };
        let last_edit = row.last_admin_edit;
        Ok(Some(Seen {
            item: self.item(row).await?,
            last_edit,
        }))
    }

    async fn update(&self, edit: Edit<'_>) -> Result<AdminItem, CanonicalError> {
        // The only editable field, so it is there.
        let is_enabled = value::<bool>(edit.fields, "enabled")?.unwrap_or_default();
        self.service
            .enable_as_product_admin(edit.scope, edit.id, is_enabled, edit.revision, edit.key)
            .await?;
        let seen = self.get(edit.scope, edit.id).await?;
        seen.map(|seen| seen.item)
            .ok_or_else(|| failed(&"the webhook vanished"))
    }
}

/// The view of the deliveries.
pub struct AdminDeliveries(pub Arc<DBProvider<DbError>>);

fn delivery_item(row: &delivery::Model) -> AdminItem {
    let data = json!({
        "webhook_id": row.webhook_id,
        "webhook_name": row.webhook_name,
        "event_type": row.event_type,
        "election_id": row.election_id,
        "test": row.test,
        "status": row.status,
        "attempts": row.attempts,
        "response_status": row.response_status,
        "last_attempt_at": row.last_attempt_at,
        "created_at": row.created_at,
    });
    ADMIN_DELIVERY.item(row.id, row.owner_tenant_id, row.revision, data)
}

#[async_trait]
impl AdminView for AdminDeliveries {
    async fn list(
        &self,
        scope: &AccessScope,
        query: &AdminQuery,
    ) -> Result<AdminPage, CanonicalError> {
        use delivery::Column as C;
        let only = matching(
            query.q.as_deref(),
            &[C::WebhookName],
            &[C::Id, C::OwnerTenantId, C::WebhookId, C::ElectionId],
        );
        let conn = self.0.conn().map_err(|e| failed(&e))?;
        let (rows, next_cursor) =
            page(&conn, scope, only, query.into(), &delivery_listing()).await?;
        Ok(AdminPage {
            items: rows.iter().map(delivery_item).collect(),
            next_cursor,
        })
    }

    async fn get(&self, scope: &AccessScope, id: Uuid) -> Result<Option<Seen>, CanonicalError> {
        let conn = self.0.conn().map_err(|e| failed(&e))?;
        let row = delivery::Entity::find()
            .secure()
            .scope_with(scope)
            .filter(Condition::all().add(delivery::Column::Id.eq(id)))
            .one(&conn)
            .await
            .map_err(|e| failed(&e))?;
        Ok(row.map(|row| Seen {
            item: delivery_item(&row),
            last_edit: None,
        }))
    }
}

#[cfg(test)]
#[path = "admin_tests.rs"]
mod admin_tests;
