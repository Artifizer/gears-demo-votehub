//! Storage of Notification Manager (DESIGN §7.4). Rows about webhooks and elections carry
//! `owner_tenant_id` and are read and written with the scope of the PDP through the secure
//! ORM. Signing secrets are in `CredStore`; a webhook names its own.
//!
//! | Table | Rows |
//! |-------|------|
//! | `vh_notifications_webhooks` | webhooks |
//! | `vh_notifications_deliveries` | one per event and webhook, with its body and attempts |
//! | `vh_notifications_messages` | one per mail and recipient; addresses are looked up when it is sent |
//! | `vh_notifications_processed_events` | ids of handled events: an event counts once |
//! | `vh_notifications_consumer_groups` | the gear's consumer group at Event Broker, kept across restarts |
//! | `evbk_consumer_offsets` | how far each partition is consumed, written with what an event led to |

pub mod admin;
pub mod entity;
mod mapping;
pub mod migrations;
pub mod store;

pub use admin::{AdminDeliveries, AdminWebhooks};
pub use store::{InTransaction, SqlNotificationStore};
