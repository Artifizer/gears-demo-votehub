//! Storage of Onboarding: schema `vh_onboarding` (DESIGN §6.5). Planned in phase 5,
//! written in phase 6 as `SeaORM` entities and migrations. Passwords are never stored:
//! they go straight to the identity provider.
//!
//! | Table | Key columns |
//! |-------|-------------|
//! | `signups` | id, email_hash, tenant_id, user_id, step, status, created_at (saga state; steps idempotent by id) |
//! | `rate_limits` | key (IP or email hash), window_start, count |
