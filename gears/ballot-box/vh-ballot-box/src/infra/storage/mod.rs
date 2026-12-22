//! Storage of Ballot Box (DESIGN §7.2). Every row carries `owner_tenant_id` and is read
//! and written with the scope of the PDP through the secure ORM.
//!
//! | Table | Rows |
//! |-------|------|
//! | `vh_ballot_box_participations` | who voted; unique (`election_id`, `voter_id`): the database allows one ballot |
//! | `vh_ballot_box_ballots_open` | open ballots with their voter |
//! | `vh_ballot_box_ballots_pending` | secret ballots of running elections, encrypted ([`seal`]) |
//! | `vh_ballot_box_ballots_sealed` | secret ballots of elections that are over, mixed: a random id and the choices, no voter, time or order |
//! | `vh_ballot_box_voter_counters` | ballots accepted per election, held below the plan's voter limit |
//! | outbox tables | `accepted` events, written with the ballot |

pub mod admin;
pub mod entity;
pub mod migrations;
pub mod seal;
pub mod store;

pub use admin::AdminCounters;
pub use seal::BallotSeal;
pub use store::SqlBallotStore;
