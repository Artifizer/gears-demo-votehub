//! Product Admin gear (DESIGN §5, §6.4; docs/arch/product-administration.md).
//!
//! The registry, search and reads go to the `AdminResourcesV1` provider of the gear that
//! owns the resource; changes go through [`domain::Changes`], which writes the audit first.
//! REST under `/cf/product-admin/v1`.
#![deny(clippy::disallowed_methods)]

pub mod api;
pub mod config;
pub mod contract;
pub mod domain;
pub mod gear;
pub mod gts;
pub mod infra;

pub use gear::ProductAdmin;
