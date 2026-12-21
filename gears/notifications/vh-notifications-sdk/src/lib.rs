//! Notification Manager contract (DESIGN §5, §7.4, §12).
//!
//! [`NotificationsApi`] is the transport-neutral contract; [`NotificationsApiRest`]
//! projects it onto `/cf/notifications/v1`. A webhook's signing secret is write-only:
//! it goes to the credential store and only its reference comes back. Notifications
//! never carry ballot choices (ADR-0006).

pub mod contract;
pub mod error;
pub mod gts;
pub mod models;
pub mod rest;

pub use contract::{NotificationsApi, notifications_api_ir};
pub use error::{DeliveryResourceError, MessageResourceError, WebhookResourceError};
pub use rest::{NotificationsApiRest, notifications_api_rest_http_binding};

#[cfg(feature = "rest-client")]
pub use rest::{NotificationsApiRestClient, NotificationsApiRestResolvingClient};
