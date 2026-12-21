//! Election Manager gear (DESIGN §5, §7.1): election definitions, lifecycle and
//! scheduler, eligibility snapshot frozen at opening, results release.
//!
//! Phase 5 ships the contract ([`vh_elections_sdk::ElectionsApi`]), its REST routes,
//! the GTS types the gear owns and the PEP call of every method; each method then
//! answers `501 Unimplemented` until phase 7 implements it.
#![deny(clippy::disallowed_methods)]

pub mod api;
pub mod config;
pub mod contract;
pub mod domain;
pub mod gear;
pub mod gts;
pub mod infra;

pub use gear::Elections;
