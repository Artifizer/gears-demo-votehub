//! Resource errors of the Election Manager contract (RFC 9457 problem details).

use toolkit_canonical_errors::resource_error;

/// Errors about an election (`gts.vh.votehub.elections.election.v1~`).
#[resource_error(gts_id!("vh.votehub.elections.election.v1~"))]
pub struct ElectionResourceError;

/// Errors about an election's eligibility (`gts.vh.votehub.elections.eligibility.v1~`).
#[resource_error(gts_id!("vh.votehub.elections.eligibility.v1~"))]
pub struct EligibilityResourceError;
