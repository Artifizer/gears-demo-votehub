//! Product Admin gear (DESIGN §5, §6.4; docs/arch/product-administration.md).
//!
//! Phase 5 ships the contract ([`vh_product_admin_sdk::ProductAdminApi`]), its REST routes under
//! `/cf/product-admin/v1`, the GTS types the gear owns and the PEP call of every method; each
//! method then answers `501 Unimplemented` until phase 7 implements it.
#![deny(clippy::disallowed_methods)]

pub mod api;
pub mod config;
pub mod contract;
pub mod domain;
pub mod gear;
pub mod gts;
pub mod infra;

pub use gear::ProductAdmin;
