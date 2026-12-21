//! Licensing contract (DESIGN §5, §7.6, §12; PRD §10).
//!
//! [`LicensingApi`] is the transport-neutral contract; [`LicensingApiRest`] projects it
//! onto `/cf/licensing/v1`. Limits are enforced through the platform License Resolver
//! and Quota Enforcement (feature `secret_ballots`, allocation `active_elections`,
//! limit `voters_per_election`); this contract manages which plan an account holds.

pub mod contract;
pub mod error;
pub mod gts;
pub mod models;
pub mod rest;

pub use contract::{LicensingApi, licensing_api_ir};
pub use error::{CatalogResourceError, LicenseResourceError};
pub use rest::{LicensingApiRest, licensing_api_rest_http_binding};

#[cfg(feature = "rest-client")]
pub use rest::{LicensingApiRestClient, LicensingApiRestResolvingClient};
