//! Election Manager domain: rules and state machines, no HTTP or database types.

pub mod ports;
pub mod rules;
pub mod scheduler;
pub mod service;
mod transitions;

#[cfg(test)]
pub(crate) mod test_support;

pub use service::ElectionService;
