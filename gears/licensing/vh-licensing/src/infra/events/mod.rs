//! Events of Licensing (DESIGN §11.1). Planned in phase 5, written in phase 7.
//!
//! Produces `plan_changed` on `licensing.plans` (subject: the account's tenant) through
//! the outbox; Election Manager consumes it to raise the voter limit of scheduled and
//! open elections (VH-LIC-006). Consumes no events.
