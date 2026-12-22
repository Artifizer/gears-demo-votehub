//! Results Engine gear (DESIGN §5, §7.3).
//!
//! Counts turnout and tallies from Ballot Box's events, compares the totals with the
//! stored ballots after closing, and serves live figures and results
//! ([`vh_results_sdk::ResultsApi`], `/cf/results/v1`).
#![deny(clippy::disallowed_methods)]

pub mod api;
pub mod config;
pub mod contract;
pub mod domain;
pub mod gear;
pub mod gts;
pub mod infra;

pub use gear::Results;
