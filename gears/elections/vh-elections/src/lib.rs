//! Election Manager gear (DESIGN §5, §7.1): election definitions, lifecycle and
//! scheduler, eligibility snapshot frozen at opening, results release.
//!
//! Serves [`vh_elections_sdk::ElectionsApi`] under `/cf/elections/v1`. Groups, voters and
//! the licence come from Resource Group, Access and Licensing; every change of state
//! leaves through the transactional outbox to the Event Broker. Releasing results waits
//! for the Results Engine.
#![deny(clippy::disallowed_methods)]

pub mod api;
pub mod config;
pub mod contract;
pub mod domain;
pub mod gear;
pub mod gts;
pub mod infra;

pub use gear::Elections;
