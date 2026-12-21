//! [`ElectionStore`] on the secure ORM.

use std::collections::BTreeSet;
use std::sync::Arc;

use async_trait::async_trait;
use sea_orm::sea_query::Query;
use sea_orm::{
    ActiveModelTrait, ActiveValue::Set, ColumnTrait, Condition, EntityTrait, Order, QueryFilter,
};
use toolkit::api::odata::parse_orderby;
use toolkit_canonical_errors::CanonicalError;
use toolkit_db::odata::{FieldMap, LimitCfg, paginate_with_odata};
use toolkit_db::outbox::Wake;
use toolkit_db::secure::{
    DBRunner, ScopableEntity, SecureDeleteExt, SecureEntityExt, SecureInsertExt,
    SecureInsertManyExt, SecureUpdateExt,
};
use toolkit_db::{DBProvider, DbError, DbTx};
use toolkit_odata::filter::FieldKind;
use toolkit_odata::{
    CursorV1, Error as ODataError, ODataQuery, Page, SortDir, parse_filter_string,
    short_filter_hash,
};
use toolkit_security::AccessScope;
use uuid::Uuid;
use vh_elections_sdk::models::{
    Election, ElectionPage, ElectionStatus, ListQuery, VoterElectionPage,
};

use super::entity::{election, eligible_group, option, question, voter};
use super::mapping;
use crate::domain::ports::{Change, ElectionStore, StoreError, Stored, Work};
use crate::domain::rules;
use crate::infra::events::EventSink;

/// Rows inserted with one statement: `SQLite` and PostgreSQL bound the parameters.
const INSERT_CHUNK: usize = 1000;
/// Elections per page.
const PAGES: LimitCfg = LimitCfg {
    default: 25,
    max: 100,
};

/// Elections in the gear's database; their events go to `events` in the same
/// transaction.
pub struct SqlElectionStore {
    db: Arc<DBProvider<DbError>>,
    events: Arc<dyn EventSink>,
}

impl SqlElectionStore {
    /// A store on `db`.
    #[must_use]
    pub fn new(db: Arc<DBProvider<DbError>>, events: Arc<dyn EventSink>) -> Self {
        Self { db, events }
    }

    async fn page<D>(
        &self,
        scope: &AccessScope,
        only: Condition,
        query: &ListQuery,
        map: fn(election::Model) -> Result<D, StoreError>,
    ) -> Result<(Vec<D>, Option<String>), StoreError> {
        let query = odata(query)?;
        let conn = self.db.conn().map_err(|e| failed(&e))?;
        let select = election::Entity::find()
            .secure()
            .scope_with(scope)
            .filter(only)
            .into_inner();
        let page: Page<election::Model> = paginate_with_odata(
            select,
            &conn,
            &query,
            &fields(),
            ("id", SortDir::Desc),
            PAGES,
            |row| row,
        )
        .await
        .map_err(|err| match err {
            ODataError::Db(err) => failed(&err),
            err => StoreError::Query(err.into()),
        })?;
        let items = page.items.into_iter().map(map).collect::<Result<_, _>>()?;
        Ok((items, page.page_info.next_cursor))
    }
}

fn failed(err: &dyn std::fmt::Display) -> StoreError {
    StoreError::Failed(err.to_string())
}

/// Fields a list can be filtered and ordered by.
fn fields() -> FieldMap<election::Entity> {
    use election::Column as C;
    FieldMap::<election::Entity>::new()
        .insert_with_extractor("id", C::Id, FieldKind::Uuid, |m| m.id.to_string())
        .insert_with_extractor("title", C::Title, FieldKind::String, |m| m.title.clone())
        .insert_with_extractor("status", C::Status, FieldKind::String, |m| m.status.clone())
        .insert_with_extractor("secrecy", C::Secrecy, FieldKind::String, |m| {
            m.secrecy.clone()
        })
        .insert_with_extractor("opens_at", C::OpensAt, FieldKind::DateTimeUtc, |m| {
            m.opens_at.to_rfc3339()
        })
        .insert_with_extractor("closes_at", C::ClosesAt, FieldKind::DateTimeUtc, |m| {
            m.closes_at.to_rfc3339()
        })
        .insert_with_extractor("created_at", C::CreatedAt, FieldKind::DateTimeUtc, |m| {
            m.created_at.to_rfc3339()
        })
        .insert_with_extractor("owner_tenant_id", C::OwnerTenantId, FieldKind::Uuid, |m| {
            m.owner_tenant_id.to_string()
        })
        .insert("collection_group_id", C::CollectionGroupId, FieldKind::Uuid)
}

/// The list query in the toolkit's terms, checked as its own extractor checks it.
fn odata(query: &ListQuery) -> Result<ODataQuery, StoreError> {
    let invalid = |err: ODataError| StoreError::Query(err.into());
    let mut parsed = ODataQuery::new();
    if let Some(filter) = query.filter.as_deref().filter(|f| !f.trim().is_empty()) {
        let expr = parse_filter_string(filter)
            .map_err(|err| StoreError::Query(CanonicalError::from(err)))?
            .into_expr();
        if let Some(hash) = short_filter_hash(Some(&expr)) {
            parsed = parsed.with_filter_hash(hash);
        }
        parsed = parsed.with_filter(expr);
    }
    if query.cursor.is_some() && query.orderby.is_some() {
        return Err(invalid(ODataError::OrderWithCursor));
    }
    if let Some(cursor) = &query.cursor {
        let cursor = CursorV1::decode(cursor).map_err(|_| invalid(ODataError::InvalidCursor))?;
        parsed = parsed.with_cursor(cursor);
    } else {
        let order = query.orderby.as_deref().unwrap_or("opens_at desc");
        parsed = parsed.with_order(parse_orderby(order).map_err(invalid)?);
    }
    match query.limit {
        Some(0) => return Err(invalid(ODataError::InvalidLimit)),
        Some(limit) => parsed = parsed.with_limit(limit),
        None => {}
    }
    Ok(parsed)
}

/// The rows of `E` that belong to the election.
async fn parts<E>(
    conn: &impl DBRunner,
    scope: &AccessScope,
    of: Condition,
    position: Option<E::Column>,
) -> Result<Vec<E::Model>, StoreError>
where
    E: EntityTrait + ScopableEntity,
    E::Column: ColumnTrait + Copy,
{
    let mut select = E::find().secure().scope_with(scope).filter(of);
    if let Some(position) = position {
        select = select.order_by(position, Order::Asc);
    }
    select.all(conn).await.map_err(|e| failed(&e))
}

async fn insert_rows<A>(tx: &DbTx<'_>, scope: &AccessScope, rows: Vec<A>) -> Result<(), StoreError>
where
    A: ActiveModelTrait + Send + 'static,
    A::Entity: ScopableEntity + EntityTrait<ActiveModel = A>,
    <A::Entity as EntityTrait>::Column: ColumnTrait + Copy,
{
    let mut rows = rows.into_iter().peekable();
    while rows.peek().is_some() {
        let chunk: Vec<A> = rows.by_ref().take(INSERT_CHUNK).collect();
        // The rows carry the tenant of the election the scope was made from.
        A::Entity::insert_many(chunk)
            .secure()
            .scope_unchecked(scope)
            .map_err(|e| failed(&e))?
            .exec(tx)
            .await
            .map_err(|e| failed(&e))?;
    }
    Ok(())
}

async fn insert_definition(tx: &DbTx<'_>, election: &Election) -> Result<(), StoreError> {
    let own = AccessScope::for_tenant(election.owner_tenant_id);
    let (questions, options) = mapping::question_rows(election);
    insert_rows(tx, &own, questions).await?;
    insert_rows(tx, &own, options).await?;
    insert_rows(tx, &own, mapping::group_rows(election)).await
}

async fn delete_definition(tx: &DbTx<'_>, tenant_id: Uuid, id: Uuid) -> Result<(), StoreError> {
    async fn delete<E>(tx: &DbTx<'_>, own: &AccessScope, of: Condition) -> Result<(), StoreError>
    where
        E: EntityTrait + ScopableEntity,
        E::Column: ColumnTrait + Copy,
    {
        E::delete_many()
            .secure()
            .scope_with(own)
            .filter(of)
            .exec(tx)
            .await
            .map(drop)
            .map_err(|e| failed(&e))
    }
    let own = AccessScope::for_tenant(tenant_id);
    let of = |column: sea_orm::sea_query::SimpleExpr| Condition::all().add(column);
    delete::<option::Entity>(tx, &own, of(option::Column::ElectionId.eq(id))).await?;
    delete::<question::Entity>(tx, &own, of(question::Column::ElectionId.eq(id))).await?;
    delete::<eligible_group::Entity>(tx, &own, of(eligible_group::Column::ElectionId.eq(id))).await
}

/// `id`, unless it changed since `revision`.
fn unchanged(id: Uuid, revision: i64) -> Condition {
    Condition::all()
        .add(election::Column::Id.eq(id))
        .add(election::Column::Revision.eq(revision))
}

async fn save(
    tx: &DbTx<'_>,
    scope: &AccessScope,
    change: &Change,
    events: &dyn EventSink,
) -> Result<Option<Vec<Wake>>, StoreError> {
    let election = &change.election;
    let mut row = mapping::election_row(change)?;
    // Never written by a change.
    row.id = sea_orm::ActiveValue::NotSet;
    row.owner_tenant_id = sea_orm::ActiveValue::NotSet;
    let updated = election::Entity::update_many()
        .set(row)
        .filter(unchanged(election.id, change.revision))
        .secure()
        .scope_with(scope)
        .exec(tx)
        .await
        .map_err(|e| failed(&e))?;
    if updated.rows_affected == 0 {
        return Ok(None);
    }
    if change.definition {
        delete_definition(tx, election.owner_tenant_id, election.id).await?;
        insert_definition(tx, election).await?;
    }
    if let Some(voters) = &change.snapshot {
        insert_rows(
            tx,
            &AccessScope::for_tenant(election.owner_tenant_id),
            snapshot_rows(election, voters),
        )
        .await?;
    }
    events.record(tx, election, &change.notices).await.map(Some)
}

fn snapshot_rows(election: &Election, voters: &BTreeSet<Uuid>) -> Vec<voter::ActiveModel> {
    voters
        .iter()
        .map(|user_id| voter::ActiveModel {
            election_id: Set(election.id),
            user_id: Set(*user_id),
            owner_tenant_id: Set(election.owner_tenant_id),
        })
        .collect()
}

impl From<DbError> for StoreError {
    fn from(err: DbError) -> Self {
        failed(&err)
    }
}

#[async_trait]
impl ElectionStore for SqlElectionStore {
    async fn insert(&self, scope: &AccessScope, election: &Election) -> Result<(), StoreError> {
        let scope = scope.clone();
        let draft = Change {
            election: election.clone(),
            revision: 0,
            unit_held: false,
            definition: true,
            snapshot: None,
            notices: Vec::new(),
        };
        self.db
            .db()
            .transaction_ref_mapped(move |tx| {
                Box::pin(async move {
                    let row = mapping::election_row(&draft)?;
                    election::Entity::insert(row.clone())
                        .secure()
                        .scope_with_model(&scope, &row)
                        .map_err(|e| failed(&e))?
                        .exec(tx)
                        .await
                        .map_err(|e| failed(&e))?;
                    insert_definition(tx, &draft.election).await
                })
            })
            .await
    }

    async fn find(&self, scope: &AccessScope, id: Uuid) -> Result<Option<Stored>, StoreError> {
        let conn = self.db.conn().map_err(|e| failed(&e))?;
        let Some(row) = election::Entity::find()
            .secure()
            .scope_with(scope)
            .filter(Condition::all().add(election::Column::Id.eq(id)))
            .one(&conn)
            .await
            .map_err(|e| failed(&e))?
        else {
            return Ok(None);
        };
        let own = AccessScope::for_tenant(row.owner_tenant_id);
        let of = |column: sea_orm::sea_query::SimpleExpr| Condition::all().add(column);
        let questions = parts::<question::Entity>(
            &conn,
            &own,
            of(question::Column::ElectionId.eq(id)),
            Some(question::Column::Position),
        )
        .await?;
        let options = parts::<option::Entity>(
            &conn,
            &own,
            of(option::Column::ElectionId.eq(id)),
            Some(option::Column::Position),
        )
        .await?;
        let groups = parts::<eligible_group::Entity>(
            &conn,
            &own,
            of(eligible_group::Column::ElectionId.eq(id)),
            None,
        )
        .await?;
        let (revision, unit_held) = (row.revision, row.unit_held);
        Ok(Some(Stored {
            election: mapping::election(row, questions, options, groups)?,
            revision,
            unit_held,
        }))
    }

    async fn list(
        &self,
        scope: &AccessScope,
        query: &ListQuery,
    ) -> Result<ElectionPage, StoreError> {
        let (items, next_cursor) = self
            .page(scope, Condition::all(), query, mapping::summary)
            .await?;
        Ok(ElectionPage { items, next_cursor })
    }

    async fn list_eligible(
        &self,
        scope: &AccessScope,
        voter: Uuid,
        query: &ListQuery,
    ) -> Result<VoterElectionPage, StoreError> {
        // Only narrows the rows the scope permits.
        let invited = Query::select()
            .column(voter::Column::ElectionId)
            .from(voter::Entity)
            .and_where(voter::Column::UserId.eq(voter))
            .to_owned();
        let only = Condition::all().add(election::Column::Id.in_subquery(invited));
        let (items, next_cursor) = self
            .page(scope, only, query, mapping::voter_election)
            .await?;
        Ok(VoterElectionPage { items, next_cursor })
    }

    async fn save(&self, scope: &AccessScope, change: Change) -> Result<bool, StoreError> {
        let scope = scope.clone();
        let events = Arc::clone(&self.events);
        let saved = self
            .db
            .db()
            .transaction_ref_mapped(move |tx| {
                Box::pin(async move { save(tx, &scope, &change, events.as_ref()).await })
            })
            .await?;
        let Some(wakes) = saved else {
            return Ok(false);
        };
        for wake in wakes {
            wake.fire();
        }
        Ok(true)
    }

    async fn delete(&self, scope: &AccessScope, stored: &Stored) -> Result<bool, StoreError> {
        let scope = scope.clone();
        let (id, tenant_id) = (stored.election.id, stored.election.owner_tenant_id);
        let revision = stored.revision;
        self.db
            .db()
            .transaction_ref_mapped(move |tx| {
                Box::pin(async move {
                    let deleted = election::Entity::delete_many()
                        .secure()
                        .scope_with(&scope)
                        .filter(unchanged(id, revision))
                        .exec(tx)
                        .await
                        .map_err(|e| failed(&e))?;
                    if deleted.rows_affected == 0 {
                        return Ok(false);
                    }
                    delete_definition(tx, tenant_id, id).await?;
                    Ok(true)
                })
            })
            .await
    }

    async fn is_eligible(&self, election: &Election, voter: Uuid) -> Result<bool, StoreError> {
        let conn = self.db.conn().map_err(|e| failed(&e))?;
        let found = voter::Entity::find()
            .secure()
            .scope_with(&AccessScope::for_tenant(election.owner_tenant_id))
            .filter(
                Condition::all()
                    .add(voter::Column::ElectionId.eq(election.id))
                    .add(voter::Column::UserId.eq(voter)),
            )
            .one(&conn)
            .await
            .map_err(|e| failed(&e))?;
        Ok(found.is_some())
    }

    async fn voters(
        &self,
        election: &Election,
        after: Option<Uuid>,
        limit: u64,
    ) -> Result<Vec<Uuid>, StoreError> {
        let conn = self.db.conn().map_err(|e| failed(&e))?;
        let mut only = Condition::all().add(voter::Column::ElectionId.eq(election.id));
        if let Some(after) = after {
            only = only.add(voter::Column::UserId.gt(after));
        }
        let rows = voter::Entity::find()
            .secure()
            .scope_with(&AccessScope::for_tenant(election.owner_tenant_id))
            .filter(only)
            .order_by(voter::Column::UserId, Order::Asc)
            .limit(limit)
            .all(&conn)
            .await
            .map_err(|e| failed(&e))?;
        Ok(rows.into_iter().map(|row| row.user_id).collect())
    }

    async fn find_work(
        &self,
        work: Work,
        after: Option<Uuid>,
        limit: u64,
    ) -> Result<Vec<Uuid>, StoreError> {
        use ElectionStatus::{Closed, Draft, Open, Released, Scheduled};
        use election::Column as C;
        let is = |statuses: &[ElectionStatus]| {
            C::Status.is_in(statuses.iter().map(|status| rules::name(*status)))
        };
        let mut only = match work {
            Work::Open(now) => Condition::all()
                .add(is(&[Scheduled]))
                .add(C::OpensAt.lte(now)),
            Work::Close(now) => Condition::all().add(is(&[Open])).add(C::ClosesAt.lte(now)),
            Work::ReturnUnit(before) => Condition::all()
                .add(is(&[Draft, Closed, Released]))
                .add(C::UnitHeld.eq(true))
                .add(C::UpdatedAt.lt(before)),
            Work::Active => Condition::all().add(is(&[Scheduled, Open])),
        };
        if let Some(after) = after {
            only = only.add(C::Id.gt(after));
        }
        let conn = self.db.conn().map_err(|e| failed(&e))?;
        let rows = election::Entity::find()
            .secure()
            .scope_with(&AccessScope::allow_all())
            .filter(only)
            .order_by(C::Id, Order::Asc)
            .limit(limit)
            .all(&conn)
            .await
            .map_err(|e| failed(&e))?;
        Ok(rows.into_iter().map(|row| row.id).collect())
    }
}

#[cfg(test)]
#[path = "store_tests.rs"]
mod store_tests;
