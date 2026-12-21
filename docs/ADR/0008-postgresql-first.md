---
status: proposed
date: 2026-12-21
---

# ADR-0008: PostgreSQL first

**ID**: `vh-adr-postgresql-first`

## Context and Problem Statement

#5448 C8 asks gears to support Postgres, MariaDB and SQLite (with named exceptions).
The issue's local setup already starts PostgreSQL for Event Broker. Which databases do
VoteHub's gears support?

## Decision Drivers

* Uniqueness under concurrency, conditional counters, `SKIP LOCKED` schedulers.
* One database to run in the desktop launcher.
* Limited demo effort.

## Considered Options

1. **Postgres only for VoteHub gears** (C8a), via the secure ORM so others stay possible.
2. All three engines from day one.

## Decision Outcome

Chosen option 1. Migrations are written through sea-orm-migration without
Postgres-only features except where documented (`SKIP LOCKED`, partial indexes).
DB-behaviour tests run on Postgres through `cf-gears-test-containers`. MariaDB/SQLite
support is a later, separate decision; VoteHub is a demo app, not a platform gear, so
C8b/C8c do not bind it.

### Consequences

* Good: one engine to test thoroughly; matches the launcher.
* Bad: no SQLite-only quick start; developers run Postgres in Docker.

## Traceability

#5448 C8a; DESIGN §7, §14.
