//! Storage of Licensing: schema `vh_licensing` (DESIGN §7.6). Planned in phase 5,
//! written in phase 7 as `SeaORM` entities and migrations; every row carries
//! `owner_tenant_id` and every query goes through the secure ORM. Usage counters live
//! in platform Quota Enforcement, not here.
//!
//! | Table | Key columns |
//! |-------|-------------|
//! | `plans` | id, name, positioning, voters_per_election, active_elections, secret_ballots, list_price_cents |
//! | `licenses` | account_id (= owner_tenant_id), plan_id, overrides_json, changed_at, changed_by |
//! | outbox | toolkit-db transactional outbox (`plan_changed`) |
