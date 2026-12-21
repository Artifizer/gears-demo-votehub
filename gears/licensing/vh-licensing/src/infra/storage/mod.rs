//! Storage of Licensing: table `vh_licensing_account_plans` (DESIGN §7.6).
//!
//! The catalog is configuration ([`crate::config`]), not rows. Usage counters live in
//! platform Quota Enforcement, not here. The transactional outbox (`plan_changed`)
//! arrives with the projection of phase 7.

pub mod entity;
pub mod migrations;
pub mod repo;

pub use repo::SqlPlanStore;
