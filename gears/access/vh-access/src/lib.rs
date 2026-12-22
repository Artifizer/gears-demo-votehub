//! Access gear: roles and the interim policy decision point (DESIGN §6.3, ADR-0004).
//!
//! * serves [`vh_access_sdk::AccessApi`] under `/cf/access/v1`: the caller's own access
//!   and the role assignments of Vote Admin;
//! * is an `AuthZ` Resolver plugin: every PEP call of the platform and of VoteHub gears
//!   is answered from the role matrix ([`domain::policy`]) and the stored assignments;
//! * publishes VoteHub's Account Management tenant types.
//!
//! Platform RBAC replaces the plugin when it ships; the PEP code of the other gears does
//! not change.
#![deny(clippy::disallowed_methods)]

pub mod api;
pub mod config;
pub mod contract;
pub mod domain;
pub mod gear;
pub mod gts;
pub mod infra;

pub use gear::Access;
