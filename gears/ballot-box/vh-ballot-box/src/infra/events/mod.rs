//! Events of Ballot Box (DESIGN §11.1). Planned in phase 5, written in phase 7.
//!
//! * Produces `accepted` on the `ballot_box.ballots` topic through the outbox: election
//!   id and counts only, never a choice or (for secret ballots) a voter.
//! * Consumes the election `opened` and `closed` events (consumer group
//!   `ballot_box.intake`), idempotent by event id.
