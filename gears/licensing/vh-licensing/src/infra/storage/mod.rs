//! Storage of Licensing: tables `vh_licensing_account_plans`,
//! `vh_licensing_usage` and `vh_licensing_active_elections` (DESIGN §7.6).
//!
//! The catalog is configuration ([`crate::config`]), not rows. The usage tables hold
//! what the allocation quota of Quota Enforcement will hold once plans are projected
//! onto it (docs/arch/licensing.md §3.3). The transactional outbox (`plan_changed`)
//! arrives with the projection of phase 7.

pub mod entity;
pub mod migrations;
pub mod repo;
pub mod usage;
pub mod usage_entity;

pub use repo::SqlPlanStore;
pub use usage::SqlUsageStore;
