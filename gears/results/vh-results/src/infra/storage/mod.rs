//! Storage of Results Engine (DESIGN §7.3). Rows about elections carry `owner_tenant_id`
//! and are read and written with the scope of the PDP through the secure ORM.
//!
//! | Table | Rows |
//! |-------|------|
//! | `vh_results_figures` | one per election that has opened: phase, turnout, `seq`, compared totals, release |
//! | `vh_results_tallies` | the running tally of each question and what its method needs to count |
//! | `vh_results_turnout_hours` | ballots accepted per hour |
//! | `vh_results_processed_events` | ids of applied events: an event counts once |
//! | `vh_results_consumer_groups` | the gear's consumer group at Event Broker, kept across restarts |
//! | `evbk_consumer_offsets` | how far each partition is consumed, written with the counts |
//! | outbox tables | live figures and outcomes, written with the change they announce |
//!
//! For a secret ballot nothing here holds a choice before the totals are compared, and
//! then only sums.

pub mod admin;
pub mod entity;
pub mod migrations;
pub mod store;

pub use admin::AdminResults;
pub use store::{InTransaction, SqlResultsStore};
