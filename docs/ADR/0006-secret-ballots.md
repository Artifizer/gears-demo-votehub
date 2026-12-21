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
* `ballots_sealed(id UUIDv4, election_id, owner_tenant_id, choices_json)` — no voter id,
  no timestamp, no sequence; inserted in the same transaction as the participation.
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
* Bad (residual risk, documented in the UI help): a database superuser inspecting storage
  internals (physical row order, WAL) could try to correlate rows inserted in the same
  transaction. Future mitigation: a mixing pool that inserts sealed ballots in shuffled
  batches outside the participation transaction.

### Confirmation

E2E: for a secret election no API, export, event, log line, audit record or admin
resource relates a voter to choices; schema test asserts `ballots_sealed` has no voter
or time column.

## Pros and Cons of the Options

* Option 2 is out of scope for a platform demo and contradicts the issue's "no claim".
* Option 3 fails against anyone with DB or log access and against auditors.

## Traceability

#6713 "One accepted ballot per voter per election"; PRD VH-ANO-*; DESIGN §9.
