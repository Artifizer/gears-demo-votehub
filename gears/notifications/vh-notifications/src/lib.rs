//! Notification Manager gear (DESIGN §5, §7.4).
//!
//! Tells the outside about elections: signed webhook deliveries with their history, and
//! mails to voters (invitation, reminder, released results). It reads events, asks Election
//! Manager and Results Engine for titles and totals, and never sees a ballot.
#![deny(clippy::disallowed_methods)]

pub mod api;
pub mod config;
pub mod contract;
pub mod domain;
pub mod gear;
pub mod gts;
pub mod infra;

pub use gear::Notifications;
