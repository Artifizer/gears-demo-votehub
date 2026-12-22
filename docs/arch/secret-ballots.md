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

The guarantee is **separation**, not end-to-end cryptography: encryption keeps the operator's
database from undoing the separation, but the server itself is trusted. VoteHub makes no claim of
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
| `participations` | `id` (UUIDv4), `election_id`, `owner_tenant_id`, `voter_id`, `accepted_on` (DATE); `accepted_at` stays empty | who voted, day precision only; `UNIQUE (election_id, voter_id)` |
| `ballots_pending` | `id` (UUIDv4), `election_id`, `owner_tenant_id`, `choices_sealed` | what was chosen in a running election, encrypted (§2.2) |
| `ballots_sealed` | `id` (UUIDv4), `election_id`, `owner_tenant_id`, `choices_json` | what was chosen in an election that is over, mixed (§2.2); no voter, no time, no sequence |
| `voter_counters` | `election_id`, `accepted`, `voter_limit` | the plan's voter limit, a count only |
| outbox (toolkit-db) | event rows | `accepted` events without choices or voter id |

`ballots_open` (with `voter_id`, `choices_json`) is used only by open elections; its time is
in `participations.accepted_at`. A schema test asserts that `ballots_sealed` has no voter, time or sequence
column and that no index or foreign key links it to `participations`.

### 2.2 Encryption and mixing

A ballot and its participation must be written in one transaction, or one could exist
without the other. But PostgreSQL shows the transaction of a row (`xmin`) to everybody who
may `SELECT`, and rows lie in the table, and in a dump, in the order they came. Separate
tables alone would therefore not separate anything from a reader of the database. So:

1. **While the election runs** the choices are in `ballots_pending`, encrypted with
   AES-256-GCM under `ballot-box.sealing_key`. The key comes from the environment and is
   never stored in the database. The text is filled up to a multiple of 4 KiB, so that its
   length does not tell how many options were chosen.
2. **When it is over**, the Results Engine's first read mixes the ballots: one transaction
   deletes the pending ballots of the election and writes all of them to `ballots_sealed`,
   with new random ids and in the order of these ids. All rows share that transaction. A
   ballot accepted during the close is mixed with those already there, which are written anew.

The migration that added this also rewrote the ballots stored before it in random order.
Backups made before it still hold them as they were.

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
    BB->>EM: get_for_voting(id), as the voter
    BB->>BB: PEP gts.vh.votehub.ballot_box.ballot.v1~ cast
    BB->>M: validate(choices, method_config)
    BB->>DB: BEGIN
    BB->>DB: INSERT participations (unique) — conflict ⇒ 409 already_voted
    BB->>DB: UPDATE voter_counters … WHERE accepted < voter_limit — 0 rows ⇒ 429
    BB->>DB: INSERT ballots_pending (random id, encrypted choices)
    BB->>DB: outbox accepted {election_id, secret} — no choices, no voter
    BB->>DB: COMMIT
    BB-->>V: 200 participation receipt (election, time, receipt id)
```

* The receipt proves participation, not choices (VH-VOT-005); it is derived from the
  participation's id, never from the sealed ballot's.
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

On `elections.closed`, Results Engine waits for the events of the last ballots, then
pulls sealed ballots through Ballot Box's contract `sealed_ballots(election)`:

* the call is allowed only for Results Engine's service principal (PEP: `list`
  on `gts.vh.votehub.ballot_box.sealed_ballot.v1~`, held by `results_service` alone) and, for secret
  ballots, only once the election is closed;
* the first page mixes the ballots (§2.2);
* it pages through the ballots in **random order**, that of their random UUIDv4 ids, never
  in insertion order;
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
*k*", not a number. An election with fewer than *k* secret ballots shows its turnout and quorum and
no tallies at all; once *k* ballots were cast the tallies are shown whole.

## 4. What never contains ballot choices

| Channel | Rule | How it is enforced |
|---------|------|--------------------|
| REST / contract APIs | no endpoint returns choices with a voter or receipt; `sealed_ballots` is Results Engine only | PEP per endpoint; API leak test |
| Events | secret `accepted` events carry `election_id` only; no tally events for secret elections | schema per event type (Event Broker validates at publish); events leak test |
| Logs | ballot payloads are never logged, at any level | the `Debug` of a choice leaves it out; errors name the question and the rule only; the e2e run votes with debug logs on and searches them |
| Traces | span attributes are allow-listed; ballot payloads are never attributes | VoteHub span-field allow-list; `toolkit_trace_context` only propagates context, it does not filter (*to confirm* how the allow-list is enforced) |
| Audit | audit records name the action (`ballot cast`, `results released`), never choices | audit schema has no choice field |
| Notifications and webhooks | aggregates only, small groups suppressed (VH-INT-005) | payload schemas |
| Admin resources | no admin resource exposes sealed ballots or participations with choices | `AdminResourcesV1` implementations; admin leak test |
| Exports | aggregates only, small groups suppressed: the same view as on screen | unit tests of `vh-results`; `results.py`, `leaks.py` |

Open ballots follow the same log, trace, notification and audit rules (VH-NFR-SEC-007);
only managers and auditors may export per-voter choices of open elections, and that is a
"Next" feature (VH-ANO-001).

## 5. Configuration

| Setting | Where | Default |
|---------|-------|---------|
| `k` (small-group threshold) | Results Engine gear config, per deployment | 3 |
| `sealing_key` | Ballot Box gear config, from the environment (`BALLOT_SEALING_KEY` of the deployments) | none: required, 32 characters or more |
| secret ballots licensed | `gts.cf.core.lic.res.v1~vh.votehub.elections.secret_ballots.v1~` via License Resolver | Town Hall, Referendum |
| secrecy of an election | election definition; frozen at opening | `open` |

## 6. Residual risk

Reading the database is not enough. Whoever holds **both the sealing key and the database**
of a running election — or a backup, a replica or the WAL from that time — can relate a
`participations` row to its `ballots_pending` row and decrypt it. So keep the key apart from
the backups. Whoever controls the server sees each ballot as it arrives. VoteHub states this
in the voter help and the presenter guide (VH-ANO-015).

Losing or changing the key while a secret election runs makes its ballots unreadable: they
cannot be counted or released until the key is back.

Other limits stated plainly:

* An election with very few voters or a unanimous result reveals choices by arithmetic;
  suppression (§3.5) reduces but does not remove this.
* The acceptance event and the cast request's trace show *that* and *when* a voter
  voted. That is participation, which secret ballots do not hide from the system
  (VH-ANO-002 hides it from people: managers see turnout only).

## 7. Phase-0 state and target

Ballot Box stores and publishes as described here. `testing/e2e/events.py`, part of `make
e2e` and of CI, casts a secret ballot and searches the logs, the broker and every database
for the choice: while the election runs no database holds it in readable form; after closing
only `ballots_sealed` and the Results Engine's tallies may hold it. `testing/e2e/leaks.py`
reads every GET operation of the API, Product Admin included, as every kind of user and finds
no choice. It also looks for voters in the exported results.

### Tests

| Test | Level | Asserts |
|------|-------|---------|
| schema | unit | `ballots_sealed` has no voter, time or sequence column; no FK or index to `participations` |
| encryption and mixing | unit | pending choices are unreadable and of equal length; after the close all ballots have new ids and one random order |
| uniqueness | DB | concurrent casts by one voter: one accepted, the rest `409` |
| API leak | e2e (`leaks.py`: every GET operation, as seven users, and the export) | for a secret election, no endpoint, export or receipt relates a voter to choices, for every role including product admin |
| events leak | e2e (`events.py`, `live.py`) | every event of a secret election, read from Event Broker, has no choice and no voter field next to choices; no tally events |
| logs leak | e2e (`events.py`) | the e2e run's logs and traces contain none of the distinct choice values cast |
| admin leak | e2e (`leaks.py`) | no admin resource type returns sealed ballots or choices |
| reconciliation | unit + e2e | counts match; a dropped or extra sealed ballot fails reconciliation and blocks release |
| suppression | unit | breakdowns under *k* are suppressed |

## 8. Open points

* How the trace-attribute allow-list is enforced (lint, wrapper macro or review).
* RBAC timing affects who can call what, not the separation itself
  ([DESIGN §17](../DESIGN.md#17-open-design-questions) #1).
