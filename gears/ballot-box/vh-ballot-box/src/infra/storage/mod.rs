//! Storage of Ballot Box: schema `vh_ballot_box` (DESIGN §7.2). Planned in phase 5,
//! written in phase 7 as SeaORM entities and migrations; every row carries
//! `owner_tenant_id` and every query goes through the secure ORM. For secret ballots
//! participation and choices live in separate tables with no link (ADR-0006).
//!
//! | Table | Key columns |
//! |-------|-------------|
//! | `participations` | id, owner_tenant_id, election_id, voter_id, cast_at, receipt; unique (election_id, voter_id) |
//! | `sealed_ballots` | id, owner_tenant_id, election_id, voter_id (open ballots only), choices_json, sealed_at |
//! | outbox | toolkit-db transactional outbox (`accepted` events, no choices) |
//! | `processed_events` | consumer, event_id (idempotent consumers) |
