//! Results Engine contract (DESIGN §5, §7.3, §12).
//!
//! [`ResultsApi`] is the transport-neutral contract; [`ResultsApiRest`] projects it onto
//! `/cf/results/v1`. Live updates reach the SPA through Event Broker (`results.live`);
//! the fallback SSE relay `GET /elections/{id}/live` (ADR-0016) is a streaming route
//! the contract macros do not describe and arrives with the implementation (phase 7).

pub mod contract;
pub mod error;
pub mod gts;
pub mod models;
pub mod rest;

pub use contract::{ResultsApi, results_api_ir};
pub use error::{
    ExportResourceError, OverviewResourceError, ResultResourceError, TurnoutResourceError,
};
pub use rest::{ResultsApiRest, results_api_rest_http_binding};

#[cfg(feature = "rest-client")]
pub use rest::{ResultsApiRestClient, ResultsApiRestResolvingClient};
