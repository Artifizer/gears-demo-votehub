---
status: proposed
date: 2026-12-21
---

# ADR-0006: Secret ballots by separating participation from choices

**ID**: `vh-adr-secret-ballots`

## Context and Problem Statement

Paid tiers offer secret ballots (PRD §4.5, VH-ANO-002). The issue requires
separating participation records from choices and keeping choices out of notifications,
logs and audit views, and states that the demo makes **no claim of cryptographic
anonymity**. One accepted ballot per voter must still hold.

## Decision Drivers

* Tenant admins, managers, auditors, product admins and API consumers must not be able
  to tell what a given person chose.
* Turnout must be live; uniqueness must be enforced by the database.
* The Results Engine restart demo must still work.

## Considered Options

1. **Storage and flow separation** (below).
2. Cryptographic schemes (blind signatures, mix-nets, homomorphic tallying).
3. Store voter id with the ballot but hide it in the API.

## Decision Outcome

Chosen option 1.

* `participations(election_id, voter_id, accepted_on DATE)` — unique key; only day
  precision for secret elections.
* `ballots_pending(id UUIDv4, election_id, owner_tenant_id, choices_sealed)` — the ballots of
  a running election, inserted in the same transaction as the participation. A database
  shows which rows one transaction wrote (`xmin` in PostgreSQL) to everybody who may read
  the tables, so the choices are encrypted (AES-256-GCM, filled up to a fixed length) with a
  key that comes from the environment and is never in the database.
* `ballots_sealed(id UUIDv4, election_id, owner_tenant_id, choices_json)` — the ballots of an
  election that is over: no voter id, no timestamp, no sequence. When the Results Engine
  first reads them, all ballots of the election are decrypted and written here in one
  transaction, with new random ids and in their order, and the pending ones are deleted.
* `ballot.accepted` events for secret elections carry no choices and no voter id; live
  dashboards show **turnout only**.
* After close, the Results Engine pulls sealed ballots through a contract that streams
  them in random order, counts with the method plugins, and reconciles counts.
* There is no resubmission (PRD D4), so nothing ever needs to find a voter's sealed ballot.
* Breakdowns with fewer than *k* ballots are suppressed (*k* = 3, a deployment setting; PRD VH-ANO-013).
* Logs/traces: ballot payloads are never logged; trace attributes are allow-listed; a CI
  test scans logs from the e2e run for choice values.

### Consequences

* Good: simple, testable, honest guarantee aligned with the issue.
* Good: reading the database or a backup does not relate a voter to choices, during the
  election or after it.
* Bad: one more secret to keep. If it is lost or changed during an election, the ballots of
  that election cannot be counted.
* Bad (residual risk): whoever has both the key and the database during an election, or both
  the key and a backup or WAL from that time, can relate voters to choices. So can whoever
  controls the running server.

### Confirmation

E2E: for a secret election no API, export, event, log line, audit record or admin
resource relates a voter to choices; schema test asserts `ballots_sealed` has no voter
or time column. Unit tests assert that pending choices are unreadable and that all ballots
of an election are written anew after the close.

## Pros and Cons of the Options

* Option 2 is out of scope for a platform demo and contradicts the issue's "no claim".
* Option 3 fails against anyone with DB or log access and against auditors.

## Traceability

#6713 "One accepted ballot per voter per election"; PRD VH-ANO-*; DESIGN §9.
