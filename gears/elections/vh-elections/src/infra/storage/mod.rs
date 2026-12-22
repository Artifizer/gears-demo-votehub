//! Storage of Election Manager (DESIGN §7.1). Every row carries `owner_tenant_id`; an
//! election is read and written with the scope of the PDP through the secure ORM, its
//! parts with the scope of its tenant once the election itself was permitted.
//!
//! | Table | Rows |
//! |-------|------|
//! | `vh_elections_elections` | elections; `revision` guards concurrent changes, `unit_held` marks a unit of `active_elections` |
//! | `vh_elections_questions`, `vh_elections_options`, `vh_elections_eligible_groups` | the definition |
//! | `vh_elections_eligibility_snapshot` | eligible voters, written once at opening |
//! | outbox tables | lifecycle and invitation events, written with the change they announce |

pub mod admin;
pub mod entity;
mod mapping;
pub mod migrations;
pub mod store;

pub use admin::AdminElections;
pub use store::SqlElectionStore;
