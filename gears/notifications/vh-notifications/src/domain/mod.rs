//! What Notification Manager does, without HTTP, SMTP or the database.
//!
//! [`dispatch`] turns events into deliveries and messages, [`sending`] sends what is due,
//! [`service`] is the API.

pub mod address;
pub mod dispatch;
pub mod mail;
pub mod ports;
pub mod rate;
pub mod rules;
pub mod sending;
pub mod service;
#[cfg(test)]
pub(crate) mod test_support;

pub use dispatch::Dispatcher;
pub use sending::Sender;
pub use service::NotificationService;
