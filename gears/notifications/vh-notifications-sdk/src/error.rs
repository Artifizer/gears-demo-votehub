//! Resource errors of the Notification Manager contract (RFC 9457 problem details).

use toolkit_canonical_errors::resource_error;

/// Errors about a webhook (`gts.vh.votehub.notifications.webhook.v1~`).
#[resource_error(gts_id!("vh.votehub.notifications.webhook.v1~"))]
pub struct WebhookResourceError;

/// Errors about webhook deliveries (`gts.vh.votehub.notifications.delivery.v1~`).
#[resource_error(gts_id!("vh.votehub.notifications.delivery.v1~"))]
pub struct DeliveryResourceError;

/// Errors about sent messages (`gts.vh.votehub.notifications.message.v1~`).
#[resource_error(gts_id!("vh.votehub.notifications.message.v1~"))]
pub struct MessageResourceError;
