//! Ballot Box domain: rules and state machines, no HTTP or database types.

pub mod ports;
pub mod rules;
pub mod service;
#[cfg(test)]
pub(crate) mod test_support;

pub use service::BallotService;
