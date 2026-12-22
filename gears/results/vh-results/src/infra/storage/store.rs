//! [`ResultsStore`] on the secure ORM.

use std::collections::BTreeMap;
use std::sync::Arc;

use async_trait::async_trait;
use chrono::{DateTime, NaiveDate, Utc};
use sea_orm::sea_query::{Expr, ExprTrait, OnConflict};
use sea_orm::{
    ActiveValue::Set, ColumnTrait, Condition, EntityTrait, FromQueryResult, Order, QueryFilter,
    QuerySelect,
};
use toolkit_db::outbox::Wake;
use toolkit_db::secure::{
    DBRunner, SecureDeleteExt, SecureEntityExt, SecureInsertExt, SecureUpdateExt,
};
use toolkit_db::{DBProvider, DbError, DbTx};
use toolkit_security::AccessScope;
use uuid::Uuid;
use vh_gear_support::consumer::GroupStore;
use vh_results_sdk::models::TurnoutHour;

use super::entity::{consumer_group, figures, hour, processed_event, tally};
use crate::domain::ports::{
    Change, Figures, Phase, Reconciled, Recorder, ResultsStore, StoreError, Tally, Totals, Work,
};
use crate::infra::events::EventSink;

/// Figures in the gear's database; their events go to `events` in the same transaction.
#[derive(Clone)]
pub struct SqlResultsStore {
    db: Arc<DBProvider<DbError>>,
    events: Arc<dyn EventSink>,
}

/// The ballots of one hour in several elections.
#[derive(FromQueryResult)]
struct InHour {
    hour: DateTime<Utc>,
    accepted: i64,
}

/// Something else to write in the transaction of a change: the consumer's position.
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

impl SqlResultsStore {
    /// A store on `db`.
    #[must_use]
    pub fn new(db: Arc<DBProvider<DbError>>, events: Arc<dyn EventSink>) -> Self {
        Self { db, events }
    }

    /// Writes `change`, if any, together with `also`; `false` when its event was applied
    /// before. `also` is written in either case.
    ///
    /// # Errors
    /// Nothing is written: the figures changed meanwhile, or the store failed.
    pub async fn write(
        &self,
        change: Option<Change>,
        also: Option<Arc<dyn InTransaction>>,
    ) -> Result<bool, StoreError> {
        let events = Arc::clone(&self.events);
        let wakes = self
            .db
            .db()
            .transaction_ref_mapped(move |tx| {
                Box::pin(async move {
                    let wakes = match &change {
                        Some(change) if is_first(tx, change).await? => {
                            Some(save(tx, change, events.as_ref()).await?)
                        }
                        _ => None,
                    };
                    if let Some(also) = also {
                        also.write(tx).await?;
                    }
                    Ok::<_, StoreError>(wakes)
                })
            })
            .await?;
        let applied = wakes.is_some();
        for wake in wakes.into_iter().flatten() {
            wake.fire();
        }
        Ok(applied)
    }
}

#[async_trait]
impl GroupStore for SqlResultsStore {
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

/// Remembers the event of a change; `false` when it is known. One consumer reads an
/// election's events, so two transactions with the same event are an exception: the
/// primary key then fails the later one, and the event is delivered again.
async fn is_first(tx: &DbTx<'_>, change: &Change) -> Result<bool, StoreError> {
    let Some(event_id) = change.event_id else {
        return Ok(true);
    };
    let everything = AccessScope::allow_all();
    let known = processed_event::Entity::find()
        .secure()
        .scope_with(&everything)
        .filter(Condition::all().add(processed_event::Column::EventId.eq(event_id)))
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

async fn save(
    tx: &DbTx<'_>,
    change: &Change,
    events: &dyn EventSink,
) -> Result<Vec<Wake>, StoreError> {
    let after = &change.figures;
    let own = AccessScope::for_tenant(after.owner_tenant_id);
    let row = figures_row(after);
    if change.is_new {
        figures::Entity::insert(row.clone())
            .secure()
            .scope_with_model(&own, &row)
            .map_err(|e| failed(&e))?
            .exec(tx)
            .await
            .map_err(|e| {
                if e.is_unique_violation() {
                    StoreError::Changed
                } else {
                    failed(&e)
                }
            })?;
    } else {
        update_figures(tx, &own, after.revision, row).await?;
    }
    for (position, tally) in after.tallies.iter().enumerate() {
        save_tally(tx, &own, after, position, tally).await?;
    }
    if let Some(ballots) = change.history {
        add_to_hour(tx, &own, after, ballots).await?;
    }
    events.record(tx, after, &change.notices).await
}

/// Takes the lock of the row: whoever read the same revision writes nothing.
async fn update_figures(
    tx: &DbTx<'_>,
    own: &AccessScope,
    revision: i64,
    mut row: figures::ActiveModel,
) -> Result<(), StoreError> {
    let id = row.election_id.take().unwrap_or_default();
    // Never written by a change.
    row.owner_tenant_id = sea_orm::ActiveValue::NotSet;
    let updated = figures::Entity::update_many()
        .set(row)
        .filter(
            Condition::all()
                .add(figures::Column::ElectionId.eq(id))
                .add(figures::Column::Revision.eq(revision)),
        )
        .secure()
        .scope_with(own)
        .exec(tx)
        .await
        .map_err(|e| failed(&e))?;
    if updated.rows_affected == 0 {
        return Err(StoreError::Changed);
    }
    Ok(())
}

async fn save_tally(
    tx: &DbTx<'_>,
    own: &AccessScope,
    of: &Figures,
    position: usize,
    tally: &Tally,
) -> Result<(), StoreError> {
    use tally::Column as C;
    let row = tally::ActiveModel {
        election_id: Set(of.election_id),
        question_id: Set(tally.question_id),
        owner_tenant_id: Set(of.owner_tenant_id),
        position: Set(i32::try_from(position).unwrap_or(i32::MAX)),
        method_type: Set(tally.method_type.clone()),
        method_config: Set(tally.method_config.to_string()),
        required: Set(tally.required),
        options_json: Set(serde_json::to_string(&tally.options).map_err(|e| failed(&e))?),
        outcome_json: Set(tally.outcome.to_string()),
    };
    tally::Entity::insert(row.clone())
        .secure()
        .scope_with_model(own, &row)
        .map_err(|e| failed(&e))?
        .on_conflict_raw(
            OnConflict::columns([C::ElectionId, C::QuestionId])
                .update_column(C::OutcomeJson)
                .to_owned(),
        )
        .exec(tx)
        .await
        .map(drop)
        .map_err(|e| failed(&e))
}

async fn add_to_hour(
    tx: &DbTx<'_>,
    own: &AccessScope,
    of: &Figures,
    ballots: TurnoutHour,
) -> Result<(), StoreError> {
    use hour::Column as C;
    let accepted = signed(ballots.accepted);
    let row = hour::ActiveModel {
        election_id: Set(of.election_id),
        hour: Set(ballots.hour),
        owner_tenant_id: Set(of.owner_tenant_id),
        collection_id: Set(of.collection_id),
        accepted: Set(accepted),
    };
    // The row of the figures is locked, so nobody else writes this hour now.
    let added = hour::Entity::update_many()
        .col_expr(C::Accepted, Expr::col(C::Accepted).add(accepted))
        .filter(
            Condition::all()
                .add(C::ElectionId.eq(of.election_id))
                .add(C::Hour.eq(ballots.hour)),
        )
        .secure()
        .scope_with(own)
        .exec(tx)
        .await
        .map_err(|e| failed(&e))?;
    if added.rows_affected > 0 {
        return Ok(());
    }
    hour::Entity::insert(row.clone())
        .secure()
        .scope_with_model(own, &row)
        .map_err(|e| failed(&e))?
        .exec(tx)
        .await
        .map(drop)
        .map_err(|e| failed(&e))
}

fn signed(value: u64) -> i64 {
    i64::try_from(value).unwrap_or(i64::MAX)
}

fn count(value: i64) -> u64 {
    u64::try_from(value).unwrap_or_default()
}

const fn phase_name(phase: Phase) -> &'static str {
    match phase {
        Phase::Open => "open",
        Phase::Closed => "closed",
        Phase::Released => "released",
    }
}

fn figures_row(of: &Figures) -> figures::ActiveModel {
    let totals = of.reconciled;
    figures::ActiveModel {
        election_id: Set(of.election_id),
        owner_tenant_id: Set(of.owner_tenant_id),
        collection_id: Set(of.collection_id),
        revision: Set(of.revision + 1),
        phase: Set(phase_name(of.phase).to_owned()),
        secret: Set(of.secret),
        live: Set(of.live),
        eligible: Set(signed(of.eligible)),
        quorum_votes: Set(signed(of.quorum_votes)),
        participated: Set(signed(of.participated)),
        seq: Set(signed(of.seq)),
        published_seq: Set(signed(of.published_seq)),
        updated_at: Set(of.updated_at),
        closed_at: Set(of.closed_at),
        matched: Set(totals.map(|t| t.matched)),
        participations: Set(totals.map(|t| signed(t.participations))),
        ballots: Set(totals.map(|t| signed(t.ballots))),
        counted: Set(totals.map(|t| signed(t.counted))),
        reconciled_at: Set(totals.map(|t| t.at)),
        released_at: Set(of.released_at),
        announced_through: Set(of.announced_through),
        announced: Set(of.announced),
    }
}

fn figures_of(row: &figures::Model, tallies: Vec<Tally>) -> Result<Figures, StoreError> {
    let phase = [Phase::Open, Phase::Closed, Phase::Released]
        .into_iter()
        .find(|phase| phase_name(*phase) == row.phase)
        .ok_or_else(|| StoreError::Failed(format!("unknown phase {}", row.phase)))?;
    let reconciled = row
        .matched
        .zip(row.reconciled_at)
        .map(|(matched, at)| Reconciled {
            matched,
            participations: count(row.participations.unwrap_or_default()),
            ballots: count(row.ballots.unwrap_or_default()),
            counted: count(row.counted.unwrap_or_default()),
            at,
        });
    Ok(Figures {
        election_id: row.election_id,
        owner_tenant_id: row.owner_tenant_id,
        collection_id: row.collection_id,
        revision: row.revision,
        phase,
        secret: row.secret,
        live: row.live,
        eligible: count(row.eligible),
        quorum_votes: count(row.quorum_votes),
        participated: count(row.participated),
        seq: count(row.seq),
        published_seq: count(row.published_seq),
        updated_at: row.updated_at,
        closed_at: row.closed_at,
        reconciled,
        released_at: row.released_at,
        announced_through: row.announced_through,
        announced: row.announced,
        tallies,
    })
}

fn tally_of(row: &tally::Model) -> Result<Tally, StoreError> {
    let json = |text: &str| serde_json::from_str(text).map_err(|e| failed(&e));
    Ok(Tally {
        question_id: row.question_id,
        method_type: row.method_type.clone(),
        method_config: json(&row.method_config)?,
        required: row.required,
        options: serde_json::from_str(&row.options_json).map_err(|e| failed(&e))?,
        outcome: json(&row.outcome_json)?,
    })
}

async fn tallies(conn: &impl DBRunner, of: &figures::Model) -> Result<Vec<Tally>, StoreError> {
    tally::Entity::find()
        .secure()
        .scope_with(&AccessScope::for_tenant(of.owner_tenant_id))
        .filter(Condition::all().add(tally::Column::ElectionId.eq(of.election_id)))
        .order_by(tally::Column::Position, Order::Asc)
        .all(conn)
        .await
        .map_err(|e| failed(&e))?
        .iter()
        .map(tally_of)
        .collect()
}

/// The rows that need `work`.
fn needs(work: Work) -> Condition {
    use figures::Column as C;
    let is = |phase| C::Phase.eq(phase_name(phase));
    match work {
        Work::Quiet(since) => Condition::all()
            .add(is(Phase::Open))
            .add(C::UpdatedAt.lt(since)),
        Work::Reconcile(before) => Condition::all()
            .add(is(Phase::Open).not())
            .add(C::Matched.is_null())
            .add(C::ClosedAt.lte(before)),
        Work::Mismatched => Condition::all().add(C::Matched.eq(false)),
        Work::AwaitRelease => Condition::all()
            .add(is(Phase::Closed))
            .add(C::Matched.eq(true)),
        Work::Announce => Condition::all()
            .add(is(Phase::Released))
            .add(C::Announced.eq(false)),
        Work::Publish => Condition::all().add(Expr::col(C::PublishedSeq).lt(Expr::col(C::Seq))),
    }
}

#[async_trait]
impl Recorder for SqlResultsStore {
    async fn record(&self, change: Change) -> Result<bool, StoreError> {
        self.write(Some(change), None).await
    }
}

#[async_trait]
impl ResultsStore for SqlResultsStore {
    async fn find(&self, scope: &AccessScope, id: Uuid) -> Result<Option<Figures>, StoreError> {
        let conn = self.db.conn().map_err(|e| failed(&e))?;
        let Some(row) = figures::Entity::find()
            .secure()
            .scope_with(scope)
            .filter(Condition::all().add(figures::Column::ElectionId.eq(id)))
            .one(&conn)
            .await
            .map_err(|e| failed(&e))?
        else {
            return Ok(None);
        };
        let tallies = tallies(&conn, &row).await?;
        figures_of(&row, tallies).map(Some)
    }

    async fn page(
        &self,
        scope: &AccessScope,
        after: Option<Uuid>,
        limit: u64,
    ) -> Result<Vec<Figures>, StoreError> {
        use figures::Column as C;
        let only = after.map_or_else(Condition::all, |after| {
            Condition::all().add(C::ElectionId.gt(after))
        });
        let conn = self.db.conn().map_err(|e| failed(&e))?;
        figures::Entity::find()
            .secure()
            .scope_with(scope)
            .filter(only)
            .order_by(C::ElectionId, Order::Asc)
            .limit(limit)
            .all(&conn)
            .await
            .map_err(|e| failed(&e))?
            .into_iter()
            .map(|row| figures_of(&row, Vec::new()))
            .collect()
    }

    async fn history(&self, figures: &Figures) -> Result<Vec<TurnoutHour>, StoreError> {
        let conn = self.db.conn().map_err(|e| failed(&e))?;
        let rows = hour::Entity::find()
            .secure()
            .scope_with(&AccessScope::for_tenant(figures.owner_tenant_id))
            .filter(Condition::all().add(hour::Column::ElectionId.eq(figures.election_id)))
            .order_by(hour::Column::Hour, Order::Asc)
            .all(&conn)
            .await
            .map_err(|e| failed(&e))?;
        Ok(rows
            .into_iter()
            .map(|row| TurnoutHour {
                hour: row.hour,
                accepted: count(row.accepted),
            })
            .collect())
    }

    async fn ballots_per_day(
        &self,
        scope: &AccessScope,
        since: DateTime<Utc>,
    ) -> Result<Vec<(NaiveDate, u64)>, StoreError> {
        use hour::Column as C;
        let conn = self.db.conn().map_err(|e| failed(&e))?;
        // The hours of all elections, added up to days here: databases cut dates in
        // their own ways.
        let hours: Vec<InHour> = hour::Entity::find()
            .secure()
            .scope_with(scope)
            .filter(Condition::all().add(C::Hour.gte(since)))
            .project_all(&conn, |select| {
                let sum = Expr::col(C::Accepted).sum().cast_as("bigint");
                select
                    .select_only()
                    .column(C::Hour)
                    .column_as(sum, "accepted")
                    .group_by(C::Hour)
                    .into_model()
            })
            .await
            .map_err(|e| failed(&e))?;
        let mut days = BTreeMap::new();
        for InHour { hour, accepted } in hours {
            *days.entry(hour.date_naive()).or_default() += count(accepted);
        }
        Ok(days.into_iter().collect())
    }

    async fn totals(&self, scope: &AccessScope) -> Result<Totals, StoreError> {
        use figures::Column as C;
        let conn = self.db.conn().map_err(|e| failed(&e))?;
        let rows = figures::Entity::find()
            .secure()
            .scope_with(scope)
            .filter(Condition::all().add(C::Phase.ne(phase_name(Phase::Released))))
            .all(&conn)
            .await
            .map_err(|e| failed(&e))?;
        let is_open = |row: &&figures::Model| row.phase == phase_name(Phase::Open);
        Ok(Totals {
            open: rows.iter().filter(is_open).count() as u64,
            closed: rows.iter().filter(|row| !is_open(row)).count() as u64,
            ballots: rows
                .iter()
                .filter(is_open)
                .map(|row| count(row.participated))
                .sum(),
        })
    }

    async fn find_work(
        &self,
        work: Work,
        after: Option<Uuid>,
        limit: u64,
    ) -> Result<Vec<Uuid>, StoreError> {
        use figures::Column as C;
        let mut only = needs(work);
        if let Some(after) = after {
            only = only.add(C::ElectionId.gt(after));
        }
        let conn = self.db.conn().map_err(|e| failed(&e))?;
        let rows = figures::Entity::find()
            .secure()
            .scope_with(&AccessScope::allow_all())
            .filter(only)
            .order_by(C::ElectionId, Order::Asc)
            .limit(limit)
            .all(&conn)
            .await
            .map_err(|e| failed(&e))?;
        Ok(rows.into_iter().map(|row| row.election_id).collect())
    }

    async fn forget_events(&self, before: DateTime<Utc>) -> Result<(), StoreError> {
        let conn = self.db.conn().map_err(|e| failed(&e))?;
        processed_event::Entity::delete_many()
            .secure()
            .scope_with(&AccessScope::allow_all())
            .filter(Condition::all().add(processed_event::Column::ProcessedAt.lt(before)))
            .exec(&conn)
            .await
            .map(drop)
            .map_err(|e| failed(&e))
    }
}

#[cfg(test)]
#[path = "store_tests.rs"]
mod store_tests;
