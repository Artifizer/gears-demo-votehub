//! The audit on the secure ORM.

use std::sync::Arc;

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sea_orm::ActiveValue::Set;
use sea_orm::sea_query::Expr;
use sea_orm::{ColumnTrait, Condition, EntityTrait, Order, QueryFilter, SqlErr};
use serde::de::DeserializeOwned;
use toolkit_canonical_errors::CanonicalError;
use toolkit_db::odata::FieldMap;
use toolkit_db::secure::{ScopeError, SecureEntityExt, SecureInsertExt, SecureUpdateExt};
use toolkit_db::{DBProvider, DbError};
use toolkit_odata::filter::FieldKind;
use toolkit_security::AccessScope;
use uuid::Uuid;
use vh_gear_support::odata::ListParts;
use vh_gear_support::rows::{Listing, page};
use vh_product_admin_sdk::models::{AuditOutcome, AuditPage, AuditQuery, AuditRecord};

use super::entity::{ActiveModel, Column as C, Entity, Model};
use crate::domain::ports::{AuditStore, Entry, Settled};

/// Unsettled changes taken up at a time.
const BATCH: u64 = 100;

/// See the module.
#[derive(Clone)]
pub struct SqlAuditStore(pub Arc<DBProvider<DbError>>);

pub(super) fn failed(err: &dyn std::fmt::Display) -> CanonicalError {
    CanonicalError::internal(format!("the product-admin audit: {err}")).create()
}

const fn name(outcome: AuditOutcome) -> &'static str {
    match outcome {
        AuditOutcome::Pending => "pending",
        AuditOutcome::Applied => "applied",
        AuditOutcome::Rejected => "rejected",
    }
}

fn json<T: DeserializeOwned>(text: &str) -> Result<T, CanonicalError> {
    serde_json::from_str(text).map_err(|e| failed(&e))
}

/// The record a row holds.
pub(super) fn record(row: &Model) -> Result<AuditRecord, CanonicalError> {
    let outcomes = [
        AuditOutcome::Pending,
        AuditOutcome::Applied,
        AuditOutcome::Rejected,
    ];
    let outcome = outcomes
        .into_iter()
        .find(|outcome| name(*outcome) == row.outcome)
        .ok_or_else(|| failed(&format!("unknown outcome {}", row.outcome)))?;
    Ok(AuditRecord {
        id: row.id,
        at: row.at,
        actor_id: row.actor_id,
        action: row.action.clone(),
        target_type: row.target_type.clone(),
        target_id: row.target_id,
        target_label: row.target_label.clone(),
        owner_tenant_id: row.owner_tenant_id,
        changes: json(&row.changes_json)?,
        reason: row.reason.clone(),
        outcome,
        error: row.error.clone(),
    })
}

fn entry(row: &Model) -> Result<Entry, CanonicalError> {
    Ok(Entry {
        record: record(row)?,
        patch: json(&row.patch_json)?,
        version: u64::try_from(row.version).map_err(|e| failed(&e))?,
    })
}

/// How the audit is listed.
pub(super) fn listing() -> Listing<'static, Entity> {
    Listing {
        fields: FieldMap::<Entity>::new()
            .insert_with_extractor("id", C::Id, FieldKind::Uuid, |m| m.id.to_string())
            .insert("owner_tenant_id", C::OwnerTenantId, FieldKind::Uuid)
            .insert("actor_id", C::ActorId, FieldKind::Uuid)
            .insert("target_type", C::TargetType, FieldKind::String)
            .insert("target_id", C::TargetId, FieldKind::Uuid)
            .insert("outcome", C::Outcome, FieldKind::String)
            .insert_with_extractor("at", C::At, FieldKind::DateTimeUtc, |m| m.at.to_rfc3339()),
        order: "at desc",
    }
}

impl SqlAuditStore {
    async fn pending(
        &self,
        scope: &AccessScope,
        only: Condition,
    ) -> Result<Vec<Entry>, CanonicalError> {
        let conn = self.0.conn().map_err(|e| failed(&e))?;
        let rows = Entity::find()
            .secure()
            .scope_with(scope)
            .filter(only.add(C::Outcome.eq(name(AuditOutcome::Pending))))
            .order_by(C::At, Order::Asc)
            .limit(BATCH)
            .all(&conn)
            .await
            .map_err(|e| failed(&e))?;
        rows.iter().map(entry).collect()
    }
}

fn is_taken(err: &ScopeError) -> bool {
    matches!(err, ScopeError::Db(err)
        if matches!(err.sql_err(), Some(SqlErr::UniqueConstraintViolation(_))))
}

#[async_trait]
impl AuditStore for SqlAuditStore {
    async fn insert(&self, scope: &AccessScope, entry: &Entry) -> Result<bool, CanonicalError> {
        let record = &entry.record;
        let row = ActiveModel {
            id: Set(record.id),
            owner_tenant_id: Set(record.owner_tenant_id),
            at: Set(record.at),
            actor_id: Set(record.actor_id),
            action: Set(record.action.clone()),
            target_type: Set(record.target_type.clone()),
            target_id: Set(record.target_id),
            target_label: Set(record.target_label.clone()),
            patch_json: Set(entry.patch.to_string()),
            version: Set(i64::try_from(entry.version).map_err(|e| failed(&e))?),
            changes_json: Set(serde_json::to_string(&record.changes).map_err(|e| failed(&e))?),
            reason: Set(record.reason.clone()),
            outcome: Set(name(record.outcome).to_owned()),
            error: Set(record.error.clone()),
            settled_at: Set(None),
        };
        let conn = self.0.conn().map_err(|e| failed(&e))?;
        let inserted = Entity::insert(row.clone())
            .secure()
            .scope_with_model(scope, &row)
            .map_err(|e| failed(&e))?
            .exec(&conn)
            .await;
        match inserted {
            Ok(_) => Ok(true),
            Err(err) if is_taken(&err) => Ok(false),
            Err(err) => Err(failed(&err)),
        }
    }

    async fn find(&self, scope: &AccessScope, id: Uuid) -> Result<Option<Entry>, CanonicalError> {
        let conn = self.0.conn().map_err(|e| failed(&e))?;
        let row = Entity::find()
            .secure()
            .scope_with(scope)
            .filter(Condition::all().add(C::Id.eq(id)))
            .one(&conn)
            .await
            .map_err(|e| failed(&e))?;
        row.as_ref().map(entry).transpose()
    }

    async fn pending_of(
        &self,
        scope: &AccessScope,
        target_type: &str,
        target_id: Uuid,
    ) -> Result<Vec<Entry>, CanonicalError> {
        let target = Condition::all()
            .add(C::TargetType.eq(target_type))
            .add(C::TargetId.eq(target_id));
        self.pending(scope, target).await
    }

    async fn pending_before(
        &self,
        scope: &AccessScope,
        at: DateTime<Utc>,
    ) -> Result<Vec<Entry>, CanonicalError> {
        self.pending(scope, Condition::all().add(C::At.lt(at)))
            .await
    }

    async fn settle(
        &self,
        scope: &AccessScope,
        id: Uuid,
        settled: &Settled,
    ) -> Result<(), CanonicalError> {
        let changes = serde_json::to_string(&settled.changes).map_err(|e| failed(&e))?;
        let conn = self.0.conn().map_err(|e| failed(&e))?;
        Entity::update_many()
            .col_expr(C::Outcome, Expr::value(name(settled.outcome)))
            .col_expr(C::ChangesJson, Expr::value(changes))
            .col_expr(C::Error, Expr::value(settled.error.clone()))
            .col_expr(C::SettledAt, Expr::value(Utc::now()))
            .filter(
                Condition::all()
                    .add(C::Id.eq(id))
                    .add(C::Outcome.eq(name(AuditOutcome::Pending))),
            )
            .secure()
            .scope_with(scope)
            .exec(&conn)
            .await
            .map(drop)
            .map_err(|e| failed(&e))
    }

    async fn list(
        &self,
        scope: &AccessScope,
        query: &AuditQuery,
    ) -> Result<AuditPage, CanonicalError> {
        let parts = ListParts {
            filter: query.filter.as_deref(),
            limit: query.limit,
            cursor: query.cursor.as_deref(),
            ..ListParts::default()
        };
        let conn = self.0.conn().map_err(|e| failed(&e))?;
        let (rows, next_cursor) = page(&conn, scope, Condition::all(), parts, &listing()).await?;
        Ok(AuditPage {
            items: rows.iter().map(record).collect::<Result<_, _>>()?,
            next_cursor,
        })
    }
}
