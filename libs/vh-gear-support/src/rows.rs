//! Pages of stored rows, on the secure ORM.

use sea_orm::sea_query::{Expr, ExprTrait, Func, LikeExpr};
use sea_orm::{ColumnTrait, Condition, EntityTrait};
use toolkit_canonical_errors::CanonicalError;
use toolkit_db::odata::{FieldMap, LimitCfg, paginate_with_odata};
use toolkit_db::secure::{DBRunner, ScopableEntity, SecureEntityExt};
use toolkit_odata::{Error as ODataError, Page, SortDir};
use toolkit_security::AccessScope;
use uuid::Uuid;

use crate::odata::{ListParts, parse};

/// Rows per page of every list.
pub const PAGES: LimitCfg = LimitCfg {
    default: 25,
    max: 100,
};

/// Why there is no page.
#[derive(Debug)]
pub enum PageError {
    /// The caller's query is invalid.
    Query(CanonicalError),
    /// The database failed.
    Failed(String),
}

impl From<PageError> for CanonicalError {
    fn from(err: PageError) -> Self {
        match err {
            PageError::Query(err) => err,
            PageError::Failed(err) => Self::internal(format!("list: {err}")).create(),
        }
    }
}

/// How the rows of `E` are listed.
pub struct Listing<'a, E: EntityTrait> {
    /// Fields a list can be filtered and ordered by, with `id` among them.
    pub fields: FieldMap<E>,
    /// The order of a query without one.
    pub order: &'a str,
}

/// One page of the rows in `scope` that match `only` and the query, and the cursor of the
/// next page.
///
/// # Errors
/// See [`PageError`].
pub async fn page<E>(
    conn: &impl DBRunner,
    scope: &AccessScope,
    only: Condition,
    parts: ListParts<'_>,
    listing: &Listing<'_, E>,
) -> Result<(Vec<E::Model>, Option<String>), PageError>
where
    E: ScopableEntity + EntityTrait,
    E::Column: ColumnTrait + Copy,
    E::Model: Send + Sync,
{
    let query = parse(parts, listing.order).map_err(PageError::Query)?;
    let select = E::find()
        .secure()
        .scope_with(scope)
        .filter(only)
        .into_inner();
    let page: Page<E::Model> = paginate_with_odata(
        select,
        conn,
        &query,
        &listing.fields,
        ("id", SortDir::Desc),
        PAGES,
        |row| row,
    )
    .await
    .map_err(|err| match err {
        ODataError::Db(err) => PageError::Failed(err),
        err => PageError::Query(err.into()),
    })?;
    Ok((page.items, page.page_info.next_cursor))
}

/// Rows with the text `q` in one of the `texts`, in any case, or with one of the `ids`
/// when `q` is an id. Every row without a text.
pub fn matching<C: ColumnTrait + Copy>(q: Option<&str>, texts: &[C], ids: &[C]) -> Condition {
    let Some(q) = q.map(str::trim).filter(|q| !q.is_empty()) else {
        return Condition::all();
    };
    let mut any = Condition::any();
    if let Ok(id) = Uuid::parse_str(q) {
        for column in ids {
            any = any.add(column.eq(id));
        }
    }
    let mut pattern = String::from("%");
    for character in q.to_lowercase().chars() {
        if matches!(character, '\\' | '%' | '_') {
            pattern.push('\\');
        }
        pattern.push(character);
    }
    pattern.push('%');
    for column in texts {
        let like = LikeExpr::new(pattern.clone()).escape('\\');
        any = any.add(Func::lower(Expr::col(*column)).like(like));
    }
    if any.is_empty() {
        // Nothing can match the text.
        return Condition::all().add(Expr::val(1).eq(0));
    }
    any
}
