//! Storage of Election Manager: schema `vh_elections` (DESIGN §7.1). Planned in phase
//! 5, written in phase 7 as SeaORM entities and migrations; every row carries
//! `owner_tenant_id` and every query goes through the secure ORM.
//!
//! | Table | Key columns |
//! |-------|-------------|
//! | `elections` | id, owner_tenant_id, collection_group_id, title, description, status, secrecy, opens_at, closes_at, quorum, results_visibility, voter_limit, released_at, released_by |
//! | `questions` | id, election_id, position, method_type, title, method_config_json |
//! | `options` | id, question_id, position, label |
//! | `eligible_groups` | election_id, group_id, include_subgroups |
//! | `eligibility_snapshot` | election_id, user_id; unique (election_id, user_id); written once at opening |
//! | outbox | toolkit-db transactional outbox (lifecycle and invitation events) |
//! | `processed_events` | consumer, event_id (idempotent consumers) |
