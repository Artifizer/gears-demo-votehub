//! Storage of Product Admin: schema `vh_product_admin`
//! (docs/arch/product-administration.md §3.4). Planned in phase 5, written in phase 7 as
//! `SeaORM` entities and migrations. The audit is append-only: the gear's database role
//! has no update or delete grant on it.
//!
//! | Table | Key columns |
//! |-------|-------------|
//! | `admin_audit` | id (`UUIDv7`), at, actor_id, actor_tenant_id, role, action, target_type, target_id, owner_tenant_id, changes_json, reason, outcome, request_id, trace_id |
//! | `overview_daily` | day, metric, value (built from lifecycle, ballot and sign-up events) |
//! | `processed_events` | consumer, event_id (idempotent consumers) |
