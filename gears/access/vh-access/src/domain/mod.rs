//! Access domain: the role matrix, the decision and the assignments.

pub mod decision;
pub mod plugin;
pub mod policy;
pub mod ports;
pub mod service;
#[cfg(test)]
pub(crate) mod test_support;

pub use decision::DecisionPoint;
pub use service::AccessService;
