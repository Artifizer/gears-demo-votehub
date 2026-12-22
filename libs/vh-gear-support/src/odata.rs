//! List queries of VoteHub's contracts in the toolkit's terms.

use toolkit::api::odata::parse_orderby;
use toolkit_canonical_errors::CanonicalError;
use toolkit_odata::{
    CursorV1, Error as ODataError, ODataQuery, parse_filter_string, short_filter_hash,
};
use vh_product_admin_sdk::models::AdminQuery;

/// The parts of a list query as a contract carries them.
#[derive(Debug, Clone, Copy, Default)]
pub struct ListParts<'a> {
    /// `$filter`.
    pub filter: Option<&'a str>,
    /// `$orderby`.
    pub orderby: Option<&'a str>,
    /// Page size.
    pub limit: Option<u64>,
    /// `next_cursor` of the previous page.
    pub cursor: Option<&'a str>,
}

impl<'a> From<&'a AdminQuery> for ListParts<'a> {
    fn from(query: &'a AdminQuery) -> Self {
        Self {
            filter: query.filter.as_deref(),
            orderby: query.orderby.as_deref(),
            limit: query.limit,
            cursor: query.cursor.as_deref(),
        }
    }
}

/// Parses `parts`, checked as the toolkit's own extractor checks them; `order` is the
/// order of a query without one.
///
/// # Errors
/// `InvalidArgument` for a malformed part.
pub fn parse(parts: ListParts<'_>, order: &str) -> Result<ODataQuery, CanonicalError> {
    let mut parsed = ODataQuery::new();
    if let Some(filter) = parts.filter.filter(|f| !f.trim().is_empty()) {
        let expr = parse_filter_string(filter)?.into_expr();
        if let Some(hash) = short_filter_hash(Some(&expr)) {
            parsed = parsed.with_filter_hash(hash);
        }
        parsed = parsed.with_filter(expr);
    }
    if parts.cursor.is_some() && parts.orderby.is_some() {
        return Err(ODataError::OrderWithCursor.into());
    }
    if let Some(cursor) = parts.cursor {
        let cursor = CursorV1::decode(cursor).map_err(|_| ODataError::InvalidCursor)?;
        parsed = parsed.with_cursor(cursor);
    } else {
        parsed = parsed.with_order(parse_orderby(parts.orderby.unwrap_or(order))?);
    }
    match parts.limit {
        Some(0) => return Err(ODataError::InvalidLimit.into()),
        Some(limit) => parsed = parsed.with_limit(limit),
        None => {}
    }
    Ok(parsed)
}

#[cfg(test)]
mod tests {
    use toolkit_canonical_errors::CanonicalError;

    use super::{ListParts, parse};

    #[test]
    fn malformed_parts_are_refused() {
        let ok = ListParts {
            filter: Some("status eq 'open'"),
            limit: Some(5),
            ..ListParts::default()
        };
        let parsed = parse(ok, "id asc").unwrap();
        assert_eq!(parsed.limit, Some(5));
        assert!(parsed.filter_hash.is_some());
        for wrong in [
            ListParts {
                filter: Some("status eq"),
                ..ListParts::default()
            },
            ListParts {
                limit: Some(0),
                ..ListParts::default()
            },
            ListParts {
                cursor: Some("?"),
                ..ListParts::default()
            },
            ListParts {
                orderby: Some("id asc"),
                cursor: Some("x"),
                ..ListParts::default()
            },
        ] {
            let refused = parse(wrong, "id asc");
            assert!(
                matches!(refused, Err(CanonicalError::InvalidArgument { .. })),
                "{refused:?}"
            );
        }
    }
}
