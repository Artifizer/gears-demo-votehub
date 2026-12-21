//! Election Manager contract (DESIGN §5, §7.1, §12).
//!
//! [`ElectionsApi`] is the transport-neutral contract: other gears resolve it from the
//! `ClientHub` (in process) or through the generated REST client. [`ElectionsApiRest`]
//! projects it onto `/cf/elections/v1`. Models are in [`models`], resource errors in
//! [`error`], GTS identifiers and PEP actions in [`gts`].

pub mod contract;
pub mod error;
pub mod gts;
pub mod models;
pub mod rest;

pub use contract::{ElectionsApi, elections_api_ir};
pub use error::{ElectionResourceError, EligibilityResourceError};
pub use rest::{ElectionsApiRest, elections_api_rest_http_binding};

#[cfg(feature = "rest-client")]
pub use rest::{ElectionsApiRestClient, ElectionsApiRestResolvingClient};
