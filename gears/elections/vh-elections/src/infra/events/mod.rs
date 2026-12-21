//! Events of Election Manager (DESIGN §11). Planned in phase 5, written in phase 7.
//!
//! * Produces, through the transactional outbox: `elections.lifecycle` (`scheduled`,
//!   `unscheduled`, `opened`, `closed`, `released`) and `elections.invitations`
//!   (`invited`, one per voter at opening).
//! * Consumes, as `gts.cf.core.events.consumer_group.v1~vh.votehub.elections.manager.v1`:
//!   `results.outcomes` (`reconciled`: the release gate) and `licensing.plans`
//!   (`plan_changed`: raises voter limits), idempotent by event id.
