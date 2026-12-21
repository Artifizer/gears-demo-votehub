//! Events of Results Engine (DESIGN §11.1). Planned in phase 5, written in phase 7.
//!
//! * Consumes Ballot Box `accepted` and the election lifecycle events (consumer group
//!   `results.engine`), idempotent by event id.
//! * Produces `turnout_updated`, `tally_updated`, `public_tally_updated` on
//!   `results.live` and `reconciled`, `released_to_voter` on `results.outcomes`, through
//!   the outbox.
