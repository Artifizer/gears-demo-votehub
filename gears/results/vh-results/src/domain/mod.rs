//! Results Engine domain: rules and state machines, no HTTP or database types.

pub mod engine;
mod export;
pub mod ports;
pub mod service;
pub mod tally;

#[cfg(test)]
pub(crate) mod test_support;

pub use engine::Engine;
pub use service::ResultsService;
