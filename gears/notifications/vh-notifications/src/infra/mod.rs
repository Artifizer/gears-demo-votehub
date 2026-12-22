//! Adapters of Notification Manager: storage, events, the other gears, the credential
//! store, webhook endpoints and the mail relay.

pub mod events;
pub mod http;
pub mod platform;
pub mod secrets;
pub mod smtp;
pub mod storage;
pub mod worker;
