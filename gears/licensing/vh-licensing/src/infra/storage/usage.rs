//! [`UsageStore`] on the secure ORM: a counter per account, changed together with the
//! row that says which election holds the unit.

use std::sync::Arc;

use async_trait::async_trait;
use chrono::Utc;
use sea_orm::sea_query::{Expr, ExprTrait};
use sea_orm::{ActiveValue::Set, ColumnTrait, Condition, EntityTrait, QueryFilter};
use toolkit_db::secure::{
    SecureDeleteExt, SecureEntityExt, SecureInsertExt, SecureOnConflict, SecureUpdateExt,
};
use toolkit_db::{DBProvider, DbError, DbTx};
use toolkit_security::AccessScope;
use uuid::Uuid;

use super::usage_entity::{active_election, usage};
use crate::domain::ports::{PortError, UsageStore};

/// Units in the gear's database.
pub struct SqlUsageStore {
    db: Arc<DBProvider<DbError>>,
}

impl SqlUsageStore {
    /// A store on `db`.
    #[must_use]
    pub fn new(db: Arc<DBProvider<DbError>>) -> Self {
        Self { db }
    }
}

/// Why a transaction ended without a commit.
enum Stop {
    AtLimit,
    Failed(PortError),
}

impl From<DbError> for Stop {
    fn from(err: DbError) -> Self {
        failed(&err)
    }
}

fn failed(err: &dyn std::fmt::Display) -> Stop {
    Stop::Failed(PortError(format!("usage store: {err}")))
}

async fn allocate(
    tx: &DbTx<'_>,
    scope: &AccessScope,
    account_id: Uuid,
    election_id: Uuid,
    limit: u32,
) -> Result<(), Stop> {
    let held = active_election::Entity::find()
        .secure()
        .scope_with(scope)
        .filter(Condition::all().add(active_election::Column::ElectionId.eq(election_id)))
        .one(tx)
        .await
        .map_err(|e| failed(&e))?;
    if held.is_some() {
        return Ok(());
    }
    let counter = usage::ActiveModel {
        owner_tenant_id: Set(account_id),
        active_elections: Set(0),
    };
    // The first election of the account creates the counter; an existing one stays.
    let keep = SecureOnConflict::<usage::Entity>::columns([usage::Column::OwnerTenantId])
        .value(
            usage::Column::ActiveElections,
            Expr::col((usage::Entity, usage::Column::ActiveElections)),
        )
        .map_err(|e| failed(&e))?;
    usage::Entity::insert(counter.clone())
        .secure()
        .scope_with_model(scope, &counter)
        .map_err(|e| failed(&e))?
        .on_conflict(keep)
        .exec(tx)
        .await
        .map_err(|e| failed(&e))?;
    let taken = usage::Entity::update_many()
        .col_expr(
            usage::Column::ActiveElections,
            Expr::col(usage::Column::ActiveElections).add(1),
        )
        .filter(
            Condition::all()
                .add(usage::Column::OwnerTenantId.eq(account_id))
                .add(usage::Column::ActiveElections.lt(i64::from(limit))),
        )
        .secure()
        .scope_with(scope)
        .exec(tx)
        .await
        .map_err(|e| failed(&e))?;
    if taken.rows_affected == 0 {
        return Err(Stop::AtLimit);
    }
    let unit = active_election::ActiveModel {
        election_id: Set(election_id),
        owner_tenant_id: Set(account_id),
        allocated_at: Set(Utc::now()),
    };
    active_election::Entity::insert(unit.clone())
        .secure()
        .scope_with_model(scope, &unit)
        .map_err(|e| failed(&e))?
        .exec(tx)
        .await
        .map_err(|e| failed(&e))?;
    Ok(())
}

async fn give_back(tx: &DbTx<'_>, scope: &AccessScope, election_id: Uuid) -> Result<(), Stop> {
    let this = || Condition::all().add(active_election::Column::ElectionId.eq(election_id));
    let Some(held) = active_election::Entity::find()
        .secure()
        .scope_with(scope)
        .filter(this())
        .one(tx)
        .await
        .map_err(|e| failed(&e))?
    else {
        return Ok(());
    };
    let deleted = active_election::Entity::delete_many()
        .secure()
        .scope_with(scope)
        .filter(this())
        .exec(tx)
        .await
        .map_err(|e| failed(&e))?;
    // A concurrent return deleted the row first and counted it.
    if deleted.rows_affected == 0 {
        return Ok(());
    }
    usage::Entity::update_many()
        .col_expr(
            usage::Column::ActiveElections,
            Expr::col(usage::Column::ActiveElections).sub(1),
        )
        .filter(Condition::all().add(usage::Column::OwnerTenantId.eq(held.owner_tenant_id)))
        .secure()
        .scope_with(scope)
        .exec(tx)
        .await
        .map_err(|e| failed(&e))?;
    Ok(())
}

#[async_trait]
impl UsageStore for SqlUsageStore {
    async fn active_elections(
        &self,
        scope: &AccessScope,
        account_id: Uuid,
    ) -> Result<u32, PortError> {
        let failed = |err: &dyn std::fmt::Display| PortError(format!("usage store: {err}"));
        let conn = self.db.conn().map_err(|e| failed(&e))?;
        let row = usage::Entity::find()
            .secure()
            .scope_with(scope)
            .filter(Condition::all().add(usage::Column::OwnerTenantId.eq(account_id)))
            .one(&conn)
            .await
            .map_err(|e| failed(&e))?;
        Ok(row.map_or(0, |row| u32::try_from(row.active_elections).unwrap_or(0)))
    }

    async fn allocate(
        &self,
        scope: &AccessScope,
        account_id: Uuid,
        election_id: Uuid,
        limit: u32,
    ) -> Result<bool, PortError> {
        let scope = scope.clone();
        let taken = self
            .db
            .db()
            .transaction_ref_mapped(move |tx| {
                Box::pin(async move { allocate(tx, &scope, account_id, election_id, limit).await })
            })
            .await;
        match taken {
            Ok(()) => Ok(true),
            Err(Stop::AtLimit) => Ok(false),
            Err(Stop::Failed(err)) => Err(err),
        }
    }

    async fn give_back(&self, scope: &AccessScope, election_id: Uuid) -> Result<(), PortError> {
        let scope = scope.clone();
        let returned = self
            .db
            .db()
            .transaction_ref_mapped(move |tx| {
                Box::pin(async move { give_back(tx, &scope, election_id).await })
            })
            .await;
        match returned {
            Ok(()) | Err(Stop::AtLimit) => Ok(()),
            Err(Stop::Failed(err)) => Err(err),
        }
    }
}

#[cfg(test)]
#[path = "usage_tests.rs"]
mod usage_tests;
