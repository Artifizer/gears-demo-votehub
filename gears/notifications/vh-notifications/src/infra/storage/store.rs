//! [`NotificationStore`] on the secure ORM.

use std::sync::Arc;

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sea_orm::sea_query::{Expr, ExprTrait};
use sea_orm::{ActiveValue::Set, ColumnTrait, Condition, EntityTrait, Order, QueryFilter};
use toolkit_db::odata::FieldMap;
use toolkit_db::secure::{
    ScopableEntity, SecureDeleteExt, SecureEntityExt, SecureInsertExt, SecureUpdateExt,
};
use toolkit_db::{DBProvider, DbError, DbTx};
use toolkit_odata::filter::FieldKind;
use toolkit_security::AccessScope;
use uuid::Uuid;
use vh_gear_support::consumer::GroupStore;
use vh_gear_support::odata::ListParts;
use vh_gear_support::rows::{Listing, PageError, page};
use vh_notifications_sdk::models::{
    Delivery, DeliveryPage, DeliveryStatus, ListQuery, MessagePage, Webhook, WebhookPage,
};

use super::entity::{consumer_group, delivery, message, processed_event, webhook};
use super::mapping;
use crate::domain::mail::Template;
use crate::domain::ports::{
    DueDelivery, DueMessage, Effects, MessageOutcome, NotificationStore, Outgoing, Recorder,
    StoreError, Stored,
};

/// The gear's database.
#[derive(Clone)]
pub struct SqlNotificationStore {
    db: Arc<DBProvider<DbError>>,
}

/// Something else to write in the transaction of an event: the consumer's position.
#[async_trait]
pub trait InTransaction: Send + Sync {
    /// Writes it.
    async fn write(&self, tx: &DbTx<'_>) -> Result<(), StoreError>;
}

fn failed(err: &dyn std::fmt::Display) -> StoreError {
    StoreError::Failed(err.to_string())
}

impl From<DbError> for StoreError {
    fn from(err: DbError) -> Self {
        failed(&err)
    }
}

impl From<PageError> for StoreError {
    fn from(err: PageError) -> Self {
        match err {
            PageError::Query(err) => Self::Query(err),
            PageError::Failed(err) => Self::Failed(err),
        }
    }
}

fn is<C: ColumnTrait>(column: C, id: Uuid) -> Condition {
    Condition::all().add(column.eq(id))
}

impl SqlNotificationStore {
    /// A store on `db`.
    #[must_use]
    pub fn new(db: Arc<DBProvider<DbError>>) -> Self {
        Self { db }
    }

    /// Writes `effects`, if any, together with `also`; `false` when their event was handled
    /// before. `also` is written in either case.
    ///
    /// # Errors
    /// The store failed; nothing is written.
    pub async fn write(
        &self,
        effects: Option<Effects>,
        also: Option<Arc<dyn InTransaction>>,
    ) -> Result<bool, StoreError> {
        self.db
            .db()
            .transaction_ref_mapped(move |tx| {
                Box::pin(async move {
                    let is_new = match &effects {
                        Some(effects) if is_first(tx, effects.event_id).await? => {
                            save(tx, effects).await?;
                            true
                        }
                        _ => false,
                    };
                    if let Some(also) = also {
                        also.write(tx).await?;
                    }
                    Ok::<_, StoreError>(is_new)
                })
            })
            .await
    }

    async fn page<E, D>(
        &self,
        scope: &AccessScope,
        query: &ListQuery,
        listing: &Listing<'_, E>,
        map: fn(E::Model) -> Result<D, StoreError>,
    ) -> Result<(Vec<D>, Option<String>), StoreError>
    where
        E: ScopableEntity + EntityTrait,
        E::Column: ColumnTrait + Copy,
        E::Model: Send + Sync,
    {
        let parts = ListParts {
            filter: query.filter.as_deref(),
            orderby: query.orderby.as_deref(),
            limit: query.limit,
            cursor: query.cursor.as_deref(),
        };
        let conn = self.db.conn()?;
        let (rows, next_cursor) = page(&conn, scope, Condition::all(), parts, listing).await?;
        let items = rows.into_iter().map(map).collect::<Result<_, _>>()?;
        Ok((items, next_cursor))
    }
}

/// Fields webhooks can be filtered and ordered by.
#[must_use]
pub fn webhook_listing() -> Listing<'static, webhook::Entity> {
    use webhook::Column as C;
    let fields = FieldMap::<webhook::Entity>::new()
        .insert_with_extractor("id", C::Id, FieldKind::Uuid, |m| m.id.to_string())
        .insert_with_extractor("name", C::Name, FieldKind::String, |m| m.name.clone())
        .insert("enabled", C::Enabled, FieldKind::Bool)
        .insert("owner_tenant_id", C::OwnerTenantId, FieldKind::Uuid)
        .insert_with_extractor("created_at", C::CreatedAt, FieldKind::DateTimeUtc, |m| {
            m.created_at.to_rfc3339()
        });
    Listing {
        fields,
        order: "created_at desc",
    }
}

/// Fields deliveries can be filtered and ordered by.
#[must_use]
pub fn delivery_listing() -> Listing<'static, delivery::Entity> {
    use delivery::Column as C;
    let fields = FieldMap::<delivery::Entity>::new()
        .insert_with_extractor("id", C::Id, FieldKind::Uuid, |m| m.id.to_string())
        .insert("webhook_id", C::WebhookId, FieldKind::Uuid)
        .insert("event_id", C::EventId, FieldKind::Uuid)
        .insert("event_type", C::EventType, FieldKind::String)
        .insert("election_id", C::ElectionId, FieldKind::Uuid)
        .insert("owner_tenant_id", C::OwnerTenantId, FieldKind::Uuid)
        .insert("test", C::Test, FieldKind::Bool)
        .insert_with_extractor("status", C::Status, FieldKind::String, |m| m.status.clone())
        .insert_with_extractor("created_at", C::CreatedAt, FieldKind::DateTimeUtc, |m| {
            m.created_at.to_rfc3339()
        });
    Listing {
        fields,
        order: "created_at desc",
    }
}

/// Fields messages can be filtered and ordered by.
fn message_listing() -> Listing<'static, message::Entity> {
    use message::Column as C;
    let fields = FieldMap::<message::Entity>::new()
        .insert_with_extractor("id", C::Id, FieldKind::Uuid, |m| m.id.to_string())
        .insert("election_id", C::ElectionId, FieldKind::Uuid)
        .insert("recipient_id", C::RecipientId, FieldKind::Uuid)
        .insert("owner_tenant_id", C::OwnerTenantId, FieldKind::Uuid)
        .insert("template", C::Template, FieldKind::String)
        .insert_with_extractor("status", C::Status, FieldKind::String, |m| m.status.clone())
        .insert_with_extractor("created_at", C::CreatedAt, FieldKind::DateTimeUtc, |m| {
            m.created_at.to_rfc3339()
        });
    Listing {
        fields,
        order: "created_at desc",
    }
}

/// Remembers an event; `false` when it is known. One consumer reads an election's events,
/// so two transactions with the same event are an exception: the primary key then fails the
/// later one, and the event is delivered again.
async fn is_first(tx: &DbTx<'_>, event_id: Uuid) -> Result<bool, StoreError> {
    let everything = AccessScope::allow_all();
    let known = processed_event::Entity::find()
        .secure()
        .scope_with(&everything)
        .filter(is(processed_event::Column::EventId, event_id))
        .one(tx)
        .await
        .map_err(|e| failed(&e))?;
    if known.is_some() {
        return Ok(false);
    }
    let row = processed_event::ActiveModel {
        event_id: Set(event_id),
        processed_at: Set(Utc::now()),
    };
    processed_event::Entity::insert(row)
        .secure()
        .scope_unchecked(&everything)
        .map_err(|e| failed(&e))?
        .exec(tx)
        .await
        .map_err(|e| failed(&e))?;
    Ok(true)
}

async fn save(tx: &DbTx<'_>, effects: &Effects) -> Result<(), StoreError> {
    for outgoing in &effects.deliveries {
        let own = AccessScope::for_tenant(outgoing.delivery.owner_tenant_id);
        let row = mapping::delivery_row(outgoing)?;
        delivery::Entity::insert(row.clone())
            .secure()
            .scope_with_model(&own, &row)
            .map_err(|e| failed(&e))?
            .exec(tx)
            .await
            .map_err(|e| failed(&e))?;
    }
    let now = Utc::now();
    for new in &effects.messages {
        let own = AccessScope::for_tenant(new.owner_tenant_id);
        let row = mapping::message_row(effects.event_id, new, now);
        message::Entity::insert(row.clone())
            .secure()
            .scope_with_model(&own, &row)
            .map_err(|e| failed(&e))?
            .exec(tx)
            .await
            .map_err(|e| failed(&e))?;
    }
    if let Some(election_id) = effects.ended {
        use message::Column as C;
        let pointless = [Template::Invitation, Template::Reminder].map(Template::name);
        message::Entity::delete_many()
            .secure()
            .scope_with(&AccessScope::allow_all())
            .filter(
                is(C::ElectionId, election_id)
                    .add(C::Status.eq(mapping::status_name(DeliveryStatus::Pending)))
                    .add(C::Template.is_in(pointless)),
            )
            .exec(tx)
            .await
            .map_err(|e| failed(&e))?;
    }
    Ok(())
}

#[async_trait]
impl Recorder for SqlNotificationStore {
    async fn record(&self, effects: Effects) -> Result<bool, StoreError> {
        self.write(Some(effects), None).await
    }
}

#[async_trait]
impl NotificationStore for SqlNotificationStore {
    async fn webhooks(
        &self,
        scope: &AccessScope,
        query: &ListQuery,
    ) -> Result<WebhookPage, StoreError> {
        let by = &webhook_listing();
        let (items, next_cursor) = self.page(scope, query, by, mapping::webhook).await?;
        Ok(WebhookPage { items, next_cursor })
    }

    async fn webhook(&self, scope: &AccessScope, id: Uuid) -> Result<Option<Stored>, StoreError> {
        let conn = self.db.conn()?;
        let row = webhook::Entity::find()
            .secure()
            .scope_with(scope)
            .filter(is(webhook::Column::Id, id))
            .one(&conn)
            .await
            .map_err(|e| failed(&e))?;
        row.map(|row| {
            let revision = row.revision;
            Ok(Stored {
                webhook: mapping::webhook(row)?,
                revision,
            })
        })
        .transpose()
    }

    async fn insert_webhook(
        &self,
        scope: &AccessScope,
        webhook: &Webhook,
    ) -> Result<(), StoreError> {
        let conn = self.db.conn()?;
        let row = mapping::webhook_row(webhook)?;
        webhook::Entity::insert(row.clone())
            .secure()
            .scope_with_model(scope, &row)
            .map_err(|e| failed(&e))?
            .exec(&conn)
            .await
            .map(drop)
            .map_err(|e| failed(&e))
    }

    async fn update_webhook(
        &self,
        scope: &AccessScope,
        webhook: &Webhook,
        revision: i64,
        admin_edit: Option<Uuid>,
    ) -> Result<bool, StoreError> {
        use webhook::Column as C;
        let conn = self.db.conn()?;
        let mut update = webhook::Entity::update_many();
        if let Some(key) = admin_edit {
            update = update.col_expr(C::LastAdminEdit, Expr::value(key));
        }
        let updated = update
            .col_expr(C::Name, Expr::value(webhook.name.clone()))
            .col_expr(C::Url, Expr::value(webhook.url.clone()))
            .col_expr(
                C::EventTypesJson,
                Expr::value(mapping::to_json(&webhook.event_types)?),
            )
            .col_expr(C::Enabled, Expr::value(webhook.enabled))
            .col_expr(C::Revision, Expr::value(revision + 1))
            .filter(is(C::Id, webhook.id).add(C::Revision.eq(revision)))
            .secure()
            .scope_with(scope)
            .exec(&conn)
            .await
            .map_err(|e| failed(&e))?;
        Ok(updated.rows_affected > 0)
    }

    async fn delete_webhook(&self, scope: &AccessScope, id: Uuid) -> Result<(), StoreError> {
        let conn = self.db.conn()?;
        webhook::Entity::delete_many()
            .secure()
            .scope_with(scope)
            .filter(is(webhook::Column::Id, id))
            .exec(&conn)
            .await
            .map(drop)
            .map_err(|e| failed(&e))
    }

    async fn listeners(
        &self,
        tenants: &[Uuid],
        event_type: &str,
    ) -> Result<Vec<Webhook>, StoreError> {
        let conn = self.db.conn()?;
        let rows = webhook::Entity::find()
            .secure()
            .scope_with(&AccessScope::for_tenants(tenants.to_vec()))
            .filter(Condition::all().add(webhook::Column::Enabled.eq(true)))
            .order_by(webhook::Column::Id, Order::Asc)
            .all(&conn)
            .await
            .map_err(|e| failed(&e))?;
        let mut found = Vec::new();
        for row in rows {
            let webhook = mapping::webhook(row)?;
            if webhook.event_types.iter().any(|t| t == event_type) {
                found.push(webhook);
            }
        }
        Ok(found)
    }

    async fn deliveries(
        &self,
        scope: &AccessScope,
        query: &ListQuery,
    ) -> Result<DeliveryPage, StoreError> {
        let by = &delivery_listing();
        let (items, next_cursor) = self.page(scope, query, by, mapping::delivery).await?;
        Ok(DeliveryPage { items, next_cursor })
    }

    async fn insert_delivery(&self, outgoing: &Outgoing) -> Result<(), StoreError> {
        let conn = self.db.conn()?;
        let own = AccessScope::for_tenant(outgoing.delivery.owner_tenant_id);
        let row = mapping::delivery_row(outgoing)?;
        delivery::Entity::insert(row.clone())
            .secure()
            .scope_with_model(&own, &row)
            .map_err(|e| failed(&e))?
            .exec(&conn)
            .await
            .map(drop)
            .map_err(|e| failed(&e))
    }

    async fn due_deliveries(
        &self,
        now: DateTime<Utc>,
        limit: u64,
    ) -> Result<Vec<DueDelivery>, StoreError> {
        use delivery::Column as C;
        let conn = self.db.conn()?;
        let rows = delivery::Entity::find()
            .secure()
            .scope_with(&AccessScope::allow_all())
            .filter(
                Condition::all()
                    .add(C::Status.eq(mapping::status_name(DeliveryStatus::Pending)))
                    .add(C::NextAttemptAt.lte(now)),
            )
            .order_by(C::NextAttemptAt, Order::Asc)
            .limit(limit)
            .all(&conn)
            .await
            .map_err(|e| failed(&e))?;
        let due = rows.into_iter().map(|row| {
            let (revision, body) = (row.revision, row.body.clone());
            Ok(DueDelivery {
                outgoing: Outgoing {
                    delivery: mapping::delivery(row)?,
                    body,
                },
                revision,
            })
        });
        due.collect()
    }

    async fn claim_delivery(
        &self,
        id: Uuid,
        revision: i64,
        until: DateTime<Utc>,
    ) -> Result<bool, StoreError> {
        use delivery::Column as C;
        let conn = self.db.conn()?;
        let claimed = delivery::Entity::update_many()
            .col_expr(C::Revision, Expr::col(C::Revision).add(1))
            .col_expr(C::NextAttemptAt, Expr::value(until))
            .filter(is(C::Id, id).add(C::Revision.eq(revision)))
            .secure()
            .scope_with(&AccessScope::allow_all())
            .exec(&conn)
            .await
            .map_err(|e| failed(&e))?;
        Ok(claimed.rows_affected > 0)
    }

    async fn finish_delivery(&self, delivery: &Delivery) -> Result<(), StoreError> {
        use delivery::Column as C;
        let conn = self.db.conn()?;
        let code: Option<i32> = delivery.response_status.map(Into::into);
        delivery::Entity::update_many()
            .col_expr(C::Revision, Expr::col(C::Revision).add(1))
            .col_expr(
                C::Status,
                Expr::value(mapping::status_name(delivery.status)),
            )
            .col_expr(C::Attempts, Expr::value(i64::from(delivery.attempts)))
            .col_expr(C::ResponseStatus, Expr::value(code))
            .col_expr(
                C::HistoryJson,
                Expr::value(mapping::to_json(&delivery.history)?),
            )
            .col_expr(C::LastAttemptAt, Expr::value(delivery.last_attempt_at))
            .col_expr(C::NextAttemptAt, Expr::value(delivery.next_attempt_at))
            .filter(is(C::Id, delivery.id))
            .secure()
            .scope_with(&AccessScope::for_tenant(delivery.owner_tenant_id))
            .exec(&conn)
            .await
            .map(drop)
            .map_err(|e| failed(&e))
    }

    async fn messages(
        &self,
        scope: &AccessScope,
        query: &ListQuery,
    ) -> Result<MessagePage, StoreError> {
        let by = &message_listing();
        let (items, next_cursor) = self.page(scope, query, by, mapping::message).await?;
        Ok(MessagePage { items, next_cursor })
    }

    async fn due_messages(
        &self,
        now: DateTime<Utc>,
        limit: u64,
    ) -> Result<Vec<DueMessage>, StoreError> {
        use message::Column as C;
        let conn = self.db.conn()?;
        let rows = message::Entity::find()
            .secure()
            .scope_with(&AccessScope::allow_all())
            .filter(
                Condition::all()
                    .add(C::Status.eq(mapping::status_name(DeliveryStatus::Pending)))
                    .add(C::DueAt.lte(now)),
            )
            .order_by(C::DueAt, Order::Asc)
            .limit(limit)
            .all(&conn)
            .await
            .map_err(|e| failed(&e))?;
        rows.into_iter().map(mapping::due_message).collect()
    }

    async fn claim_message(
        &self,
        id: Uuid,
        revision: i64,
        until: DateTime<Utc>,
    ) -> Result<bool, StoreError> {
        use message::Column as C;
        let conn = self.db.conn()?;
        let claimed = message::Entity::update_many()
            .col_expr(C::Revision, Expr::col(C::Revision).add(1))
            .col_expr(C::DueAt, Expr::value(until))
            .filter(is(C::Id, id).add(C::Revision.eq(revision)))
            .secure()
            .scope_with(&AccessScope::allow_all())
            .exec(&conn)
            .await
            .map_err(|e| failed(&e))?;
        Ok(claimed.rows_affected > 0)
    }

    async fn finish_message(&self, id: Uuid, outcome: &MessageOutcome) -> Result<(), StoreError> {
        use message::Column as C;
        let conn = self.db.conn()?;
        message::Entity::update_many()
            .col_expr(C::Revision, Expr::col(C::Revision).add(1))
            .col_expr(C::Status, Expr::value(mapping::status_name(outcome.status)))
            .col_expr(C::Attempts, Expr::value(i64::from(outcome.attempts)))
            .col_expr(C::Error, Expr::value(outcome.error.clone()))
            .col_expr(C::DueAt, Expr::value(outcome.due_at))
            .col_expr(C::SentAt, Expr::value(outcome.sent_at))
            .filter(is(C::Id, id))
            .secure()
            .scope_with(&AccessScope::allow_all())
            .exec(&conn)
            .await
            .map(drop)
            .map_err(|e| failed(&e))
    }
}

#[async_trait]
impl GroupStore for SqlNotificationStore {
    async fn consumer_group(&self, name: &str) -> anyhow::Result<Option<Uuid>> {
        let conn = self.db.conn()?;
        let row = consumer_group::Entity::find()
            .secure()
            .scope_with(&AccessScope::allow_all())
            .filter(Condition::all().add(consumer_group::Column::Name.eq(name)))
            .one(&conn)
            .await?;
        Ok(row.map(|row| row.group_id))
    }

    async fn keep_consumer_group(
        &self,
        name: &str,
        known: Option<Uuid>,
        group_id: Uuid,
    ) -> anyhow::Result<Uuid> {
        use consumer_group::Column as C;
        let conn = self.db.conn()?;
        let everything = AccessScope::allow_all();
        if let Some(known) = known {
            consumer_group::Entity::update_many()
                .col_expr(C::GroupId, Expr::value(group_id))
                .filter(
                    Condition::all()
                        .add(C::Name.eq(name))
                        .add(C::GroupId.eq(known)),
                )
                .secure()
                .scope_with(&everything)
                .exec(&conn)
                .await?;
        } else {
            let row = consumer_group::ActiveModel {
                name: Set(name.to_owned()),
                group_id: Set(group_id),
            };
            let stored = consumer_group::Entity::insert(row)
                .secure()
                .scope_unchecked(&everything)?
                .exec(&conn)
                .await;
            match stored {
                Ok(_) => {}
                Err(err) if err.is_unique_violation() => {}
                Err(err) => return Err(err.into()),
            }
        }
        self.consumer_group(name)
            .await?
            .ok_or_else(|| anyhow::anyhow!("the consumer group is not stored"))
    }
}

#[cfg(test)]
#[path = "store_tests.rs"]
mod store_tests;
