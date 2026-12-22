//! Support shared by the VoteHub gears.
//!
//! * [`gts`]: GTS Type Schemas and Instances shipped as JSON files under a gear's
//!   `schemas/{types,instances}/` and published to Types Registry at gear start
//!   (DESIGN §11.1).
//! * [`pep`]: the one PEP call every endpoint makes before it touches data, and the
//!   mapping of its failures to canonical errors (AGENTS.md "Gear conventions").
//! * [`startup`]: waiting for a platform gear that starts at the same time, and not being
//!   ready until then.
//! * [`odata`]: list queries with `OData` filters, orders and cursors.
//! * `rows` (feature `rows`): pages and searches of stored rows.
//! * `consumer` (feature `consumer`): consuming events across restarts.
//! * [`tenancy`]: the account (organization) of a tenant.
//! * [`admin`]: the `AdminResourcesV1` provider each gear registers for Product Admin.
//! * `testing` (feature `test-util`): admission of a gear's documents in an in-memory
//!   Types Registry, so a schema that the registry would refuse fails a unit test.

pub mod admin;
#[cfg(feature = "consumer")]
pub mod consumer;
pub mod gts;
pub mod odata;
pub mod pep;
#[cfg(feature = "rows")]
pub mod rows;
pub mod startup;
pub mod tenancy;
#[cfg(feature = "test-util")]
pub mod testing;

pub use gts::{GtsFile, documents};
pub use pep::authorize;
