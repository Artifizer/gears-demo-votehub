//! Storage of Notification Manager: schema `vh_notifications` (DESIGN §7.4). Planned in
//! phase 5, written in phase 7 as `SeaORM` entities and migrations; every row carries
//! `owner_tenant_id` and every query goes through the secure ORM. Webhook secrets live
//! in the credential store, the table keeps their reference.
//!
//! | Table | Key columns |
//! |-------|-------------|
//! | `webhooks` | id, owner_tenant_id, url, event_types, enabled, credential_ref, created_at |
//! | `deliveries` | id, owner_tenant_id, webhook_id, event_id, event_type, status, attempts, response_status, next_attempt_at; unique (webhook_id, event_id) |
//! | `messages` | id, owner_tenant_id, recipient_id, channel, template, election_id, status, sent_at; unique (event_id, recipient_id) |
//! | `processed_events` | consumer, event_id (idempotent consumers) |
