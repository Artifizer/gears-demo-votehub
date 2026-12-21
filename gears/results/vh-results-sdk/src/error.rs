//! Resource errors of the Results Engine contract (RFC 9457 problem details).

use toolkit_canonical_errors::resource_error;

/// Errors about turnout and live state (`gts.vh.votehub.results.turnout.v1~`).
#[resource_error(gts_id!("vh.votehub.results.turnout.v1~"))]
pub struct TurnoutResourceError;

/// Errors about results (`gts.vh.votehub.results.result.v1~`).
#[resource_error(gts_id!("vh.votehub.results.result.v1~"))]
pub struct ResultResourceError;

/// Errors about the overview (`gts.vh.votehub.results.overview.v1~`).
#[resource_error(gts_id!("vh.votehub.results.overview.v1~"))]
pub struct OverviewResourceError;

/// Errors about exports (`gts.vh.votehub.results.export.v1~`).
#[resource_error(gts_id!("vh.votehub.results.export.v1~"))]
pub struct ExportResourceError;
