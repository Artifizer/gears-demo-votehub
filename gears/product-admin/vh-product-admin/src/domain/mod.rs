//! Product Admin domain: rules and state machines, no HTTP or database types.

pub mod changes;
pub mod overview;
pub mod ports;
pub mod service;
#[cfg(test)]
mod test_support;

pub use changes::Changes;
pub use service::ProductAdminService;
