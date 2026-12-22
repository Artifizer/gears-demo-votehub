//! Events of Results Engine (DESIGN §11.1).
//!
//! * [`consumer`] reads Ballot Box's `accepted` and the election lifecycle.
//! * [`sink`] publishes live figures (`results.live`) and outcomes (`results.outcomes`)
//!   through the transactional outbox.

pub mod consumer;
pub mod sink;

pub use sink::{BrokerSink, EventSink};
