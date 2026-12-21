//! GTS identifiers owned by Notification Manager (DESIGN §6.3) and the PEP actions of
//! its resource types (docs/arch/authorization.md §4).

use toolkit_gts::gts_id;

/// Resource type of a webhook.
pub const WEBHOOK_TYPE: &str = gts_id!("vh.votehub.notifications.webhook.v1~");
/// Resource type of a webhook delivery attempt.
pub const DELIVERY_TYPE: &str = gts_id!("vh.votehub.notifications.delivery.v1~");
/// Resource type of a sent message (e-mail).
pub const MESSAGE_TYPE: &str = gts_id!("vh.votehub.notifications.message.v1~");

/// Consumer group of Notification Manager (invitations, lifecycle and outcomes).
pub const CONSUMER_GROUP: &str =
    gts_id!("cf.core.events.consumer_group.v1~vh.votehub.notifications.dispatcher.v1");

/// PEP actions of the Notification Manager resource types.
pub mod actions {
    /// List webhooks, deliveries or messages.
    pub const LIST: &str = "list";
    /// Read one webhook.
    pub const GET: &str = "get";
    /// Create, change, delete or test a webhook.
    pub const CONFIGURE: &str = "configure";
}
