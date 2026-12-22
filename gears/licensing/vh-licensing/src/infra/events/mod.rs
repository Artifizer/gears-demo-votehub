//! Events of Licensing (DESIGN §11.1). Not written yet: Election Manager reads the
//! licences of its open elections every minute instead (docs/arch/licensing.md).
//!
//! Will produce `plan_changed` on `licensing.plans` (subject: the account's tenant) through
//! the outbox; Election Manager will consume it to raise the voter limit of scheduled and
//! open elections (VH-LIC-006). Consumes no events.
