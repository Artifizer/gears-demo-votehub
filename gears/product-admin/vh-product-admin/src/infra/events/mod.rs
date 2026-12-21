//! Events of Product Admin. Planned in phase 5, written in phase 7.
//!
//! Consumes election lifecycle, Ballot Box `accepted` and Licensing `plan_changed`
//! events (consumer group `admin.overview`) for the platform overview, idempotent by
//! event id. Produces no events.
