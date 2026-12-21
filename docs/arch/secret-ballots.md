# Secret ballots

| | |
|---|---|
| Status | Draft (phase 3) |
| Design | [DESIGN §7.2](../DESIGN.md#72-ballot-box-vh_ballot_box), [§8.1](../DESIGN.md#81-cast-a-ballot), [§8.2](../DESIGN.md#82-turnout-close-reconcile-release), [§9](../DESIGN.md#9-secret-ballots); [ADR-0005](../ADR/0005-gear-decomposition.md), [ADR-0006](../ADR/0006-secret-ballots.md), [ADR-0011](../ADR/0011-results-exactly-once-and-reconciliation.md) |
| Requirements | VH-ANO-001, VH-ANO-002, VH-ANO-010…013, VH-ANO-015, VH-VOT-001, VH-VOT-004, VH-VOT-005, VH-RES-012, VH-LIVE-004, VH-INT-005, VH-NFR-SEC-003, VH-NFR-SEC-007 ([PRD §4.5](../PRD.md#45-secrecy)) |

## 1. Purpose and scope

Paid plans (Town Hall, Referendum) can run an election with **secret ballots**: nobody —
tenant admin, election manager, observer, auditor, product administrator or API
consumer — can tell what a given person chose. This guide states the guarantee, how each
flow keeps it, what never contains ballot choices, the tests that prove it, and the risk
that remains.

The guarantee is **separation, not cryptography**. VoteHub makes no claim of
cryptographic anonymity (VH-ANO-015); blind signatures, mix-nets and homomorphic tallying
were rejected for a platform demo (ADR-0006).

Open ballots (VH-ANO-001) are out of scope except where a rule applies to every election
(no choices in logs, traces, notifications or audit).

## 2. The separation guarantee

For an election whose secrecy is `secret` (frozen at opening, VH-ANO-012):

1. **Participation** (who voted) and **choices** (what was chosen) are stored in
   different tables of Ballot Box's schema `vh_ballot_box`, with **no shared key, no
   voter id and no timestamp** on the stored choices (VH-ANO-010).
2. Only **Ballot Box** ever holds both, and only within the cast transaction; it
   computes no results. **Results Engine** sees choices only after close, without any
   voter reference; it accepts no ballots (ADR-0005).
3. **No API, export, event, log, trace, audit record, notification or admin resource**
   relates a voter to choices.
4. One accepted ballot per voter still holds, enforced by the database (VH-VOT-001).

### 2.1 Storage

| Table | Columns | Holds |
|-------|---------|-------|
| `participations` | `election_id`, `voter_id`, `accepted_on` (DATE) | who voted, day precision only; `UNIQUE (election_id, voter_id)` |
| `ballots_sealed` | `id` (UUIDv4), `election_id`, `owner_tenant_id`, `choices_json` | what was chosen; no voter, no time, no sequence |
| `voter_counters` | `election_id`, `accepted`, `voter_limit` | the plan's voter limit, a count only |
| outbox (toolkit-db) | event rows | `accepted` events without choices or voter id |

`ballots_open` (with `voter_id`, `choices_json`, `accepted_at`) is used only by open
elections. A schema test asserts that `ballots_sealed` has no voter, time or sequence
column and that no index or foreign key links it to `participations`.

## 3. Flows

### 3.1 Cast

```mermaid
sequenceDiagram
    participant V as Voter (SPA)
    participant BB as Ballot Box
    participant EM as Election Manager SDK
    participant M as Method plugin
    participant DB as vh_ballot_box
    V->>BB: POST /cf/ballot-box/v1/elections/{id}/ballots
    BB->>BB: PEP gts.vh.votehub.ballot_box.ballot.v1~ cast
    BB->>EM: get_for_voting(id), is_in_snapshot(id, user)
    BB->>M: validate(choices, method_config)
    BB->>DB: BEGIN
    BB->>DB: INSERT participations (unique) — conflict ⇒ 409 already_voted
    BB->>DB: UPDATE voter_counters … WHERE accepted < voter_limit — 0 rows ⇒ 429
    BB->>DB: INSERT ballots_sealed (random id, choices only)
    BB->>DB: outbox accepted {election_id} — no choices, no voter
    BB->>DB: COMMIT
    BB-->>V: 201 participation receipt (election, time, receipt id)
```

* The receipt proves participation, not choices (VH-VOT-005); it is derived from the
  participation, never from the sealed ballot's id.
* The request body is never logged; the handler's tracing span has no choice fields
  (§4).
* There is **no resubmission** (PRD decision D4, VH-VOT-004 moved to Later). Nothing
  ever needs to find "your" sealed ballot, and nothing can: no lookup by voter exists.

### 3.2 Turnout while open

Results Engine consumes `gts.cf.core.events.event.v1~vh.votehub.ballot_box.accepted.v1~`
and counts turnout exactly once ([events-and-live-updates.md](events-and-live-updates.md)
§4). For secret elections the live topic carries `turnout_updated` only; no
`tally_updated` or `public_tally_updated` is ever published (VH-LIVE-004).

### 3.3 Close and sealed-ballot streaming

On `elections.closed`, Results Engine drains the `ballots` topic up to the close, then
pulls sealed ballots through Ballot Box's contract `sealed_ballots(election)`:

* the call is allowed only for Results Engine's service principal (PEP on a dedicated
  action; *to define* in phase 5) and only for a `closed` election;
* it streams `choices_json` items in **random order** (ordered by the random UUIDv4 id or
  shuffled server-side; the choice is a phase 7 detail), never in insertion order, and
  without ids;
* the stream carries no voter, receipt or timestamp.

### 3.4 Counting and reconciliation

Results Engine counts the streamed choices with the method plugins (`VotingMethodV1::count`,
ADR-0013) and **reconciles** (VH-RES-012, ADR-0011):

| Check | Must hold |
|-------|-----------|
| consumed acceptances | = Ballot Box participation count (`counts` contract) |
| streamed sealed ballots | = participation count |
| per question, sum of option counts | = ballots that answered the question |

The outcome is stored as `reconciliation_status` and published as
`vh.votehub.results.reconciled.v1~` (topic `results.outcomes`). Election Manager allows
`release` only after reconciliation passed.

### 3.5 Small-group suppression

In secret elections, any breakdown with fewer than *k* ballots is suppressed in results,
exports, webhooks and admin views (VH-ANO-013). *k* = **3**, a deployment setting, not
per organization (PRD D5); a tenant cannot lower it. Suppressed cells show "fewer than
*k*", not a number. How "breakdown" applies to an election whose whole result has fewer
than *k* ballots is an open point (§8).

## 4. What never contains ballot choices

| Channel | Rule | How it is enforced |
|---------|------|--------------------|
| REST / contract APIs | no endpoint returns choices with a voter or receipt; `sealed_ballots` is Results Engine only | PEP per endpoint; API leak test |
| Events | secret `accepted` events carry `election_id` only; no tally events for secret elections | schema per event type (Event Broker validates at publish); events leak test |
| Logs | ballot payloads are never logged, at any level | no `Debug` of ballot DTOs in log macros (review + lint); log scan in CI |
| Traces | span attributes are allow-listed; ballot payloads are never attributes | VoteHub span-field allow-list; `toolkit_trace_context` only propagates context, it does not filter (*to confirm* how the allow-list is enforced) |
| Audit | audit records name the action (`ballot cast`, `results released`), never choices | audit schema has no choice field |
| Notifications and webhooks | aggregates only, small groups suppressed (VH-INT-005) | payload schemas |
| Admin resources | no admin resource exposes sealed ballots or participations with choices | `AdminResourcesV1` implementations; admin leak test |
| Exports | aggregates only | export schema |

Open ballots follow the same log, trace, notification and audit rules (VH-NFR-SEC-007);
only managers and auditors may export per-voter choices of open elections, and that is a
"Next" feature (VH-ANO-001).

## 5. Configuration

| Setting | Where | Default |
|---------|-------|---------|
| `k` (small-group threshold) | Results Engine gear config, per deployment | 3 |
| secret ballots licensed | `gts.cf.core.lic.res.v1~vh.votehub.elections.secret_ballots.v1~` via License Resolver | Town Hall, Referendum |
| secrecy of an election | election definition; frozen at opening | `open` |

## 6. Residual risk

A **database superuser** with access to storage internals — physical row order, the WAL,
replication streams, backups taken mid-election — could try to correlate a
`participations` row and a `ballots_sealed` row inserted in the same transaction. VoteHub
states this in the voter help and the presenter guide (VH-ANO-015).

Future mitigation (ADR-0006): a mixing pool that holds sealed ballots and inserts them in
shuffled batches outside the participation transaction. Not in the MVP: it complicates
the exactly-once and reconciliation story, and the issue asks for no cryptographic claim.

Other limits stated plainly:

* An election with very few voters or a unanimous result reveals choices by arithmetic;
  suppression (§3.5) reduces but does not remove this.
* The acceptance event and the cast request's trace show *that* and *when* a voter
  voted. That is participation, which secret ballots do not hide from the system
  (VH-ANO-002 hides it from people: managers see turnout only).

## 7. Phase-0 state and target

Phase 0 has no Ballot Box or Results Engine. Phase 5 writes the `vh-ballot-box-sdk`
contracts (`cast`, `my_participations`, `counts`, `sealed_ballots`) and the event schemas
of §4; phase 7 implements the tables, flows and tests; phase 8 runs the leak tests in
every PR.

### Tests

| Test | Level | Asserts |
|------|-------|---------|
| schema | DB (test containers) | `ballots_sealed` has no voter, time or sequence column; no FK or index to `participations` |
| uniqueness | DB | concurrent casts by one voter: one `201`, the rest `409 already_voted` |
| API leak | e2e (Playwright API) | for a secret election, no endpoint, export or receipt relates a voter to choices, for every role including product admin |
| events leak | e2e | every event of a secret election, read from Event Broker, has no choice and no voter field next to choices; no tally events |
| logs leak | e2e | the e2e run's logs and traces contain none of the distinct choice values cast |
| admin leak | e2e | no admin resource type returns sealed ballots or choices |
| reconciliation | unit + e2e | counts match; a dropped or extra sealed ballot fails reconciliation and blocks release |
| suppression | unit | breakdowns under *k* are suppressed |

## 8. Open points

* What "breakdown" covers for small elections: whether the overall tally of a secret
  election with fewer than *k* ballots is suppressed too (PRD VH-ANO-013 says "any
  breakdown"). To decide in phase 5 with the Results Engine contract.
* The PEP action and resource type that restrict `sealed_ballots` to Results Engine
  (DESIGN §6.3 lists only `cast` on `gts.vh.votehub.ballot_box.ballot.v1~`).
* How the trace-attribute allow-list is enforced (lint, wrapper macro or review).
* RBAC timing affects who can call what, not the separation itself
  ([DESIGN §17](../DESIGN.md#17-open-design-questions) #1).
