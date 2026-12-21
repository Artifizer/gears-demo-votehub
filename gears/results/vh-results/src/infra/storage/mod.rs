//! Storage of Results Engine: schema `vh_results` (DESIGN §7.3). Planned in phase 5,
//! written in phase 7 as `SeaORM` entities and migrations; every row carries
//! `owner_tenant_id` and every query goes through the secure ORM.
//!
//! | Table | Key columns |
//! |-------|-------------|
//! | `turnout` | election_id, owner_tenant_id, eligible, participated, seq, updated_at |
//! | `tallies` | election_id, question_id, method_type, state_json, seq |
//! | `results` | election_id, owner_tenant_id, reconciled_at, released_at, quorum_met, outcome_json |
//! | `exports` | id, owner_tenant_id, election_id, format, status, object_key, created_at |
//! | outbox | toolkit-db transactional outbox (live and outcome events) |
//! | `processed_events` | consumer, event_id (idempotent consumers) |
