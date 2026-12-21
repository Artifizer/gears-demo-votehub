//! Licensing gear (DESIGN §5, §7.6).
//!
//! Serves [`vh_licensing_sdk::LicensingApi`] under `/cf/licensing/v1`: the plan catalog
//! (configuration), the plan each account holds and the self-service plan change.
//! Phase 7 projects the plans onto License Enforcement and Quota Enforcement and
//! counts usage.
#![deny(clippy::disallowed_methods)]

pub mod api;
pub mod config;
pub mod contract;
pub mod domain;
pub mod gear;
pub mod gts;
pub mod infra;

pub use gear::Licensing;
