//! Access contract: VoteHub roles and role assignments (DESIGN §6.3, ADR-0004).
//!
//! [`AccessApi`] is the transport-neutral contract; [`AccessApiRest`] projects it onto
//! `/cf/access/v1`. The gear behind it is the interim policy decision point: it stores
//! who holds which role at which tenant and answers the AuthZ Resolver with them until
//! platform RBAC ships.

pub mod contract;
pub mod error;
pub mod gts;
pub mod models;
pub mod rest;

pub use contract::{AccessApi, access_api_ir};
pub use error::RoleAssignmentResourceError;
pub use rest::{AccessApiRest, access_api_rest_http_binding};

#[cfg(feature = "rest-client")]
pub use rest::{AccessApiRestClient, AccessApiRestResolvingClient};
