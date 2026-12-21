//! [`BallotStore`] on the secure ORM.

use std::sync::Arc;

use async_trait::async_trait;
use chrono::NaiveDate;
use sea_orm::sea_query::{Expr, ExprTrait};
use sea_orm::{ActiveValue::Set, ColumnTrait, Condition, EntityTrait, Order, QueryFilter};
use toolkit_db::outbox::Wake;
use toolkit_db::secure::{
    ScopeError, SecureEntityExt, SecureInsertExt, SecureOnConflict, SecureUpdateExt,
};
use toolkit_db::{DBProvider, DbError, DbTx};
use toolkit_security::AccessScope;
use uuid::Uuid;
use vh_ballot_box_sdk::models::{Choice, SealedBallot};

use super::entity::{open_ballot, participation, sealed_ballot, voter_counter};
use crate::domain::ports::{Ballot, BallotStore, CastError, Counts, StoreError, Voted};
use crate::infra::events::EventSink;

/// Ballots in the gear's database; their events go to `events` in the same transaction.
pub struct SqlBallotStore {
    db: Arc<DBProvider<DbError>>,
    events: Arc<dyn EventSink>,
}

impl SqlBallotStore {
    /// A store on `db`.
    #[must_use]
    pub fn new(db: Arc<DBProvider<DbError>>, events: Arc<dyn EventSink>) -> Self {
        Self { db, events }
    }
}

fn failed(err: &dyn std::fmt::Display) -> StoreError {
    StoreError::Failed(err.to_string())
}

impl From<DbError> for CastError {
    fn from(err: DbError) -> Self {
        Self::Store(failed(&err))
    }
}

fn write_failed(err: &ScopeError) -> CastError {
    CastError::Store(failed(err))
}

/// The voter's one participation. A secret ballot keeps only the day (ADR-0006).
async fn take_part(tx: &DbTx<'_>, scope: &AccessScope, ballot: &Ballot) -> Result<(), CastError> {
    let row = participation::ActiveModel {
        id: Set(ballot.participation_id),
        owner_tenant_id: Set(ballot.owner_tenant_id),
        election_id: Set(ballot.election_id),
        voter_id: Set(ballot.voter_id),
        accepted_on: Set(ballot.cast_at.date_naive()),
        accepted_at: Set((!ballot.secret).then_some(ballot.cast_at)),
    };
    participation::Entity::insert(row.clone())
        .secure()
        .scope_with_model(scope, &row)
        .map_err(|e| write_failed(&e))?
        .exec(tx)
        .await
        .map(drop)
        .map_err(|e| {
            if e.is_unique_violation() {
                CastError::AlreadyVoted
            } else {
                write_failed(&e)
            }
        })
}

/// Counts the ballot, unless the election is full (VH-VOT-008).
async fn take_place(tx: &DbTx<'_>, scope: &AccessScope, ballot: &Ballot) -> Result<(), CastError> {
    use voter_counter::Column as C;
    let limit = ballot.voter_limit.map(i64::from);
    let row = voter_counter::ActiveModel {
        election_id: Set(ballot.election_id),
        owner_tenant_id: Set(ballot.owner_tenant_id),
        accepted: Set(0),
        voter_limit: Set(limit),
    };
    // The first ballot creates the counter; later ones bring the limit up to date.
    let known = SecureOnConflict::<voter_counter::Entity>::columns([C::ElectionId])
        .update_columns([C::VoterLimit])
        .map_err(|e| write_failed(&e))?;
    voter_counter::Entity::insert(row.clone())
        .secure()
        .scope_with_model(scope, &row)
        .map_err(|e| write_failed(&e))?
        .on_conflict(known)
        .exec(tx)
        .await
        .map_err(|e| write_failed(&e))?;
    let mut has_room = Condition::all().add(C::ElectionId.eq(ballot.election_id));
    if let Some(limit) = limit {
        has_room = has_room.add(C::Accepted.lt(limit));
    }
    let taken = voter_counter::Entity::update_many()
        .col_expr(C::Accepted, Expr::col(C::Accepted).add(1))
        .filter(has_room)
        .secure()
        .scope_with(scope)
        .exec(tx)
        .await
        .map_err(|e| write_failed(&e))?;
    if taken.rows_affected == 0 {
        return Err(CastError::LimitReached);
    }
    Ok(())
}

async fn keep_choices(
    tx: &DbTx<'_>,
    scope: &AccessScope,
    ballot: &Ballot,
) -> Result<(), CastError> {
    let choices_json = serde_json::to_string(&ballot.choices).map_err(|e| failed(&e))?;
    let id = Set(Uuid::new_v4());
    if ballot.secret {
        let row = sealed_ballot::ActiveModel {
            id,
            owner_tenant_id: Set(ballot.owner_tenant_id),
            election_id: Set(ballot.election_id),
            choices_json: Set(choices_json),
        };
        sealed_ballot::Entity::insert(row.clone())
            .secure()
            .scope_with_model(scope, &row)
            .map_err(|e| write_failed(&e))?
            .exec(tx)
            .await
            .map_err(|_| ballot_not_stored())?;
    } else {
        let row = open_ballot::ActiveModel {
            id,
            owner_tenant_id: Set(ballot.owner_tenant_id),
            election_id: Set(ballot.election_id),
            voter_id: Set(ballot.voter_id),
            choices_json: Set(choices_json),
        };
        open_ballot::Entity::insert(row.clone())
            .secure()
            .scope_with_model(scope, &row)
            .map_err(|e| write_failed(&e))?
            .exec(tx)
            .await
            .map_err(|_| ballot_not_stored())?;
    }
    Ok(())
}

/// A database may quote the row it refuses, so its message is not passed on.
fn ballot_not_stored() -> StoreError {
    StoreError::Failed("the ballot could not be written".to_owned())
}

/// The message of a JSON error may quote the text.
fn choices(json: &str) -> Result<Vec<Choice>, StoreError> {
    serde_json::from_str(json)
        .map_err(|_| StoreError::Failed("a stored ballot is not readable".to_owned()))
}

fn voted(row: &participation::Model) -> Voted {
    Voted {
        id: row.id,
        election_id: row.election_id,
        cast_on: row.accepted_on,
        cast_at: row.accepted_at,
    }
}

#[async_trait]
impl BallotStore for SqlBallotStore {
    async fn cast(&self, scope: &AccessScope, ballot: Ballot) -> Result<(), CastError> {
        let scope = scope.clone();
        let events = Arc::clone(&self.events);
        let wakes: Vec<Wake> = self
            .db
            .db()
            .transaction_ref_mapped(move |tx| {
                Box::pin(async move {
                    take_part(tx, &scope, &ballot).await?;
                    take_place(tx, &scope, &ballot).await?;
                    keep_choices(tx, &scope, &ballot).await?;
                    Ok::<_, CastError>(events.accepted(tx, &ballot).await?)
                })
            })
            .await?;
        for wake in wakes {
            wake.fire();
        }
        Ok(())
    }

    async fn participation(
        &self,
        scope: &AccessScope,
        election_id: Uuid,
        voter_id: Uuid,
    ) -> Result<Option<Voted>, StoreError> {
        use participation::Column as C;
        let conn = self.db.conn().map_err(|e| failed(&e))?;
        let row = participation::Entity::find()
            .secure()
            .scope_with(scope)
            .filter(
                Condition::all()
                    .add(C::ElectionId.eq(election_id))
                    .add(C::VoterId.eq(voter_id)),
            )
            .one(&conn)
            .await
            .map_err(|e| failed(&e))?;
        Ok(row.as_ref().map(voted))
    }

    async fn participations(
        &self,
        scope: &AccessScope,
        voter_id: Uuid,
        after: Option<(NaiveDate, Uuid)>,
        limit: u64,
    ) -> Result<Vec<Voted>, StoreError> {
        use participation::Column as C;
        let mut only = Condition::all().add(C::VoterId.eq(voter_id));
        if let Some((day, id)) = after {
            only = only.add(
                Condition::any().add(C::AcceptedOn.lt(day)).add(
                    Condition::all()
                        .add(C::AcceptedOn.eq(day))
                        .add(C::Id.gt(id)),
                ),
            );
        }
        let conn = self.db.conn().map_err(|e| failed(&e))?;
        let rows = participation::Entity::find()
            .secure()
            .scope_with(scope)
            .filter(only)
            .order_by(C::AcceptedOn, Order::Desc)
            .order_by(C::Id, Order::Asc)
            .limit(limit)
            .all(&conn)
            .await
            .map_err(|e| failed(&e))?;
        Ok(rows.iter().map(voted).collect())
    }

    async fn open_choices(
        &self,
        scope: &AccessScope,
        election_id: Uuid,
        voter_id: Uuid,
    ) -> Result<Option<Vec<Choice>>, StoreError> {
        use open_ballot::Column as C;
        let conn = self.db.conn().map_err(|e| failed(&e))?;
        let row = open_ballot::Entity::find()
            .secure()
            .scope_with(scope)
            .filter(
                Condition::all()
                    .add(C::ElectionId.eq(election_id))
                    .add(C::VoterId.eq(voter_id)),
            )
            .one(&conn)
            .await
            .map_err(|e| failed(&e))?;
        row.map(|row| choices(&row.choices_json)).transpose()
    }

    async fn accepted(&self, scope: &AccessScope, election_id: Uuid) -> Result<u64, StoreError> {
        let conn = self.db.conn().map_err(|e| failed(&e))?;
        let row = voter_counter::Entity::find()
            .secure()
            .scope_with(scope)
            .filter(Condition::all().add(voter_counter::Column::ElectionId.eq(election_id)))
            .one(&conn)
            .await
            .map_err(|e| failed(&e))?;
        Ok(row.map_or(0, |row| u64::try_from(row.accepted).unwrap_or(0)))
    }

    async fn count(
        &self,
        scope: &AccessScope,
        election_id: Uuid,
        secret: bool,
    ) -> Result<Counts, StoreError> {
        let conn = self.db.conn().map_err(|e| failed(&e))?;
        let participations = participation::Entity::find()
            .secure()
            .scope_with(scope)
            .filter(Condition::all().add(participation::Column::ElectionId.eq(election_id)))
            .count(&conn)
            .await
            .map_err(|e| failed(&e))?;
        let ballots = if secret {
            sealed_ballot::Entity::find()
                .secure()
                .scope_with(scope)
                .filter(Condition::all().add(sealed_ballot::Column::ElectionId.eq(election_id)))
                .count(&conn)
                .await
        } else {
            open_ballot::Entity::find()
                .secure()
                .scope_with(scope)
                .filter(Condition::all().add(open_ballot::Column::ElectionId.eq(election_id)))
                .count(&conn)
                .await
        }
        .map_err(|e| failed(&e))?;
        Ok(Counts {
            participations,
            ballots,
        })
    }

    async fn ballots(
        &self,
        scope: &AccessScope,
        election_id: Uuid,
        secret: bool,
        after: Option<Uuid>,
        limit: u64,
    ) -> Result<Vec<SealedBallot>, StoreError> {
        let conn = self.db.conn().map_err(|e| failed(&e))?;
        if secret {
            use sealed_ballot::Column as C;
            let mut only = Condition::all().add(C::ElectionId.eq(election_id));
            if let Some(after) = after {
                only = only.add(C::Id.gt(after));
            }
            let rows = sealed_ballot::Entity::find()
                .secure()
                .scope_with(scope)
                .filter(only)
                .order_by(C::Id, Order::Asc)
                .limit(limit)
                .all(&conn)
                .await
                .map_err(|e| failed(&e))?;
            rows.into_iter()
                .map(|row| {
                    Ok(SealedBallot {
                        id: row.id,
                        voter_id: None,
                        choices: choices(&row.choices_json)?,
                    })
                })
                .collect()
        } else {
            use open_ballot::Column as C;
            let mut only = Condition::all().add(C::ElectionId.eq(election_id));
            if let Some(after) = after {
                only = only.add(C::Id.gt(after));
            }
            let rows = open_ballot::Entity::find()
                .secure()
                .scope_with(scope)
                .filter(only)
                .order_by(C::Id, Order::Asc)
                .limit(limit)
                .all(&conn)
                .await
                .map_err(|e| failed(&e))?;
            rows.into_iter()
                .map(|row| {
                    Ok(SealedBallot {
                        id: row.id,
                        voter_id: Some(row.voter_id),
                        choices: choices(&row.choices_json)?,
                    })
                })
                .collect()
        }
    }
}

#[cfg(test)]
#[path = "store_tests.rs"]
mod store_tests;
