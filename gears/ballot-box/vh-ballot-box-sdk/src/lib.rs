//! Ballot Box contract (DESIGN §5, §7.2, §12).
//!
//! [`BallotBoxApi`] is the transport-neutral contract; [`BallotBoxApiRest`] projects it
//! onto `/cf/ballot-box/v1`. Models are in [`models`], resource errors in [`error`],
//! GTS identifiers and PEP actions in [`gts`]. Ballot choices never appear in logs,
//! traces, audit records or notifications (ADR-0006).

pub mod contract;
pub mod error;
pub mod gts;
pub mod models;
pub mod rest;

pub use contract::{BallotBoxApi, ballot_box_api_ir};
pub use error::{
    BallotFormResourceError, BallotResourceError, ParticipationResourceError,
    SealedBallotResourceError,
};
pub use rest::{BallotBoxApiRest, ballot_box_api_rest_http_binding};

#[cfg(feature = "rest-client")]
pub use rest::{BallotBoxApiRestClient, BallotBoxApiRestResolvingClient};
