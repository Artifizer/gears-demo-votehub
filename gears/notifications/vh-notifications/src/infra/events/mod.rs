//! Events of Notification Manager (DESIGN §11.1). Planned in phase 5, written in
//! phase 7.
//!
//! Consumes election invitations and lifecycle events and results outcomes (consumer
//! group `notifications.dispatcher`), idempotent by event id; sends e-mail and webhook
//! deliveries. Produces no events.
