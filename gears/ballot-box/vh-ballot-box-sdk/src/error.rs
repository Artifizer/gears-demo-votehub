//! Resource errors of the Ballot Box contract (RFC 9457 problem details).

use toolkit_canonical_errors::resource_error;

/// Errors about a ballot (`gts.vh.votehub.ballot_box.ballot.v1~`).
#[resource_error(gts_id!("vh.votehub.ballot_box.ballot.v1~"))]
pub struct BallotResourceError;

/// Errors about a ballot form (`gts.vh.votehub.ballot_box.ballot_form.v1~`).
#[resource_error(gts_id!("vh.votehub.ballot_box.ballot_form.v1~"))]
pub struct BallotFormResourceError;

/// Errors about a participation record (`gts.vh.votehub.ballot_box.participation.v1~`).
#[resource_error(gts_id!("vh.votehub.ballot_box.participation.v1~"))]
pub struct ParticipationResourceError;

/// Errors about sealed ballots (`gts.vh.votehub.ballot_box.sealed_ballot.v1~`).
#[resource_error(gts_id!("vh.votehub.ballot_box.sealed_ballot.v1~"))]
pub struct SealedBallotResourceError;
