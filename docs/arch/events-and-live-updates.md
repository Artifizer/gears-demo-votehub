# Events and live updates

| | |
|---|---|
| Status | Draft (phase 3) |
| Design | [DESIGN §8.2](../DESIGN.md#82-turnout-close-reconcile-release), [§8.3](../DESIGN.md#83-recovery-demo), [§8.5](../DESIGN.md#85-live-dashboards-through-event-broker), [§11](../DESIGN.md#11-events), [§14](../DESIGN.md#14-deployment); [ADR-0011](../ADR/0011-results-exactly-once-and-reconciliation.md), [ADR-0012](../ADR/0012-events-and-transactional-outbox.md), [ADR-0016](../ADR/0016-live-dashboards-via-event-broker.md) |
| Requirements | VH-LIVE-001…006, VH-RES-015, VH-NOT-003, VH-INT-001, VH-ANO-010, VH-NFR-PERF-002 ([PRD §8](../PRD.md#8-live-results)) |

## 1. Purpose and scope

This guide describes how VoteHub moves state changes between its gears and to browsers
through the platform **Event Broker**: the topics and event types VoteHub registers, who
produces and consumes them, how exactly-once effects are built on at-least-once
delivery, and how dashboards receive live figures over server-sent events (SSE).

Out of scope: webhook delivery (DESIGN §8.4), the secret-ballot rules themselves
([secret-ballots.md](secret-ballots.md)), and RBAC role definitions (DESIGN §6.3).

Platform facts below come from the Event Broker gear in gears-rust
(`gears/system/event-broker/docs/DESIGN.md`, `docs/openapi.yaml`,
`docs/features/0004-consumption-transport.md`, `event-broker-sdk`). Where a fact could
not be confirmed in those sources it is marked *to confirm*.

## 2. Model

### 2.1 Topics and event types

A **topic** is an instance of `gts.cf.core.events.topic.v1~` (fields `id`,
`description`, optional `retention` as an ISO 8601 duration). An **event type** is a
schema derived from `gts.cf.core.events.event.v1~`; it narrows `data` and fixes the
traits `topic`, `allowed_subject_types` and `partition_key` (`x-gts-traits`). Event
types are immutable: a change is a new `.v2~` type.

VoteHub's topics, copied from DESIGN §11.1 (event-type cells omit the common prefix
`gts.cf.core.events.event.v1~`):

| Topic | Retention | Event types | Producer |
|-------|-----------|-------------|----------|
| `gts.cf.core.events.topic.v1~vh.votehub.elections.lifecycle.v1` | 90 d | `vh.votehub.elections.scheduled.v1~`, `vh.votehub.elections.opened.v1~`, `vh.votehub.elections.closed.v1~`, `vh.votehub.elections.released.v1~` | Election Manager |
| `gts.cf.core.events.topic.v1~vh.votehub.elections.invitations.v1` | 30 d | `vh.votehub.elections.invited.v1~` | Election Manager |
| `gts.cf.core.events.topic.v1~vh.votehub.ballot_box.ballots.v1` | until reconciled + 30 d (see §9) | `vh.votehub.ballot_box.accepted.v1~` | Ballot Box |
| `gts.cf.core.events.topic.v1~vh.votehub.results.live.v1` | 1 d | `vh.votehub.results.turnout_updated.v1~`, `vh.votehub.results.tally_updated.v1~`, `vh.votehub.results.public_tally_updated.v1~` | Results Engine |
| `gts.cf.core.events.topic.v1~vh.votehub.results.outcomes.v1` | 90 d | `vh.votehub.results.reconciled.v1~`, `vh.votehub.results.released_to_voter.v1~` | Results Engine |
| `gts.cf.core.events.topic.v1~vh.votehub.licensing.plans.v1` | 90 d | `vh.votehub.licensing.plan_changed.v1~` | Licensing |

Subject type: `gts.vh.votehub.elections.election.v1~` for every election event (subject
= election id); `gts.cf.core.am.tenant.v1~` for `plan_changed` (subject = account id).

### 2.2 Event envelope

Every event uses the base envelope of `gts.cf.core.events.event.v1~`:

| Field | VoteHub value |
|-------|---------------|
| `id` | UUIDv4 minted by the producer inside the business transaction; the idempotency key of consumers |
| `type` | the full event-type id |
| `subject_tenant` | the election's (or account's) tenant — the broker gates delivery by it |
| `source` | producing crate, e.g. `vh-ballot-box` |
| `subject`, `subject_type` | election id and `gts.vh.votehub.elections.election.v1~` |
| `subject_owner` | the recipient user for `invited` and `released_to_voter`; absent otherwise |
| `occurred_at` | producer time of the state change |
| `trace_parent` | from `toolkit_trace_context::current_traceparent()` |
| `data` | the type's payload (§2.3) |

`partition`, `sequence` and `sequence_time` are stamped by the broker on read. VoteHub
event types set `partition_key` to `/subject`, so all events of one election keep their
order (the task engine does the same with `/subject`); `plan_changed` keeps the default
`/subject_tenant`.

### 2.3 Payloads (`data`)

Proposed contracts, fixed in phase 5 as schema files:

| Event type (suffix) | `data` |
|---------------------|--------|
| `elections.scheduled` / `closed` | `election_id`, `at` |
| `elections.opened` | `election_id`, `eligible_count`, `secrecy`, `results_visibility` |
| `elections.released` | `election_id`, result summary (aggregates only, small groups suppressed) |
| `elections.invited` | `election_id`, `title`, `closes_at` |
| `ballot_box.accepted` | `election_id`, `secret`; for an open ballot also `choices` (per question), never the voter |
| `results.turnout_updated` | `election_id`, `seq`, `accepted`, `eligible`, `by_hour[]`, `quorum` progress |
| `results.tally_updated` / `public_tally_updated` | `election_id`, `seq`, per question and option counts |
| `results.reconciled` | `election_id`, `status`, `accepted_total`, `counted_total` |
| `results.released_to_voter` | `election_id`, `released_at` |
| `licensing.plan_changed` | `account_id`, `plan_id`, previous `plan_id` |

No payload carries a voter id next to choices; secret elections never carry choices on
any topic (VH-LIVE-004, [secret-ballots.md](secret-ballots.md)).

### 2.4 Schema files and registration

Each producing gear ships its topic instances and event-type schemas, and each consuming
gear its consumer-group instances, as JSON files in its implementation crate, split as
gears-rust's task engine does (`gears/task-engine/docs/schemas/types/`,
`.../instances/`):

```text
gears/<name>/vh-<name>/schemas/types/<event type id>.schema.json
gears/<name>/vh-<name>/schemas/instances/<topic or consumer group id>.json
```

For example, Results Engine ships
`schemas/types/gts.cf.core.events.event.v1~vh.votehub.results.turnout_updated.v1~.schema.json`
and, under `schemas/instances/`, a JSON file named after its topic instance
`gts.cf.core.events.topic.v1~vh.votehub.results.live.v1`.

At gear start (`init`), each gear embeds its files and calls Types Registry's
`register_entities` (`types-registry-sdk`, `PlatformTypesRegistryApi`) with a
`PlatformSecurityContext` and an idempotency key, so a restart re-registers without
error. Event Broker loads the registered topics and event types into its specification
cache (`bulk_load` at start, then its `specification_refresh` worker), so the start
order of Event Broker and VoteHub gears does not matter (refresh interval *to confirm*).
A topic's storage is provisioned on its first event (Event Broker feature 0006). Event
Broker validates every published payload against the registered schema (VH-LIVE-006).

## 3. Producers: transactional outbox

([ADR-0012](../ADR/0012-events-and-transactional-outbox.md).) A gear never publishes
directly. It builds the Event Broker SDK's `OutboxSetup` once at start (managed
registration in `ProducerMode::Chained`, its topics and event-type patterns, an outbox
queue) and, inside the business transaction, calls `OutboxProducer::enqueue(txn, event)`
through `toolkit_db::outbox::in_transaction`. The outbox row commits with the business
rows or not at all; the outbox processor delivers it to ingest and retries until ingest
acknowledges. With a managed registration, ingest deduplicates the outbox's retries.

The outbox tables live in the gear's own schema (toolkit-db outbox, one table prefix per
gear). Ingest may still store an event twice after an ambiguous backend failure (Event
Broker feature 0007 §2.2), so consumers must be idempotent regardless.

## 4. Backend consumers

### 4.1 Consumer groups

From DESIGN §11.2:

| Consumer group | Gear | Topics |
|----------------|------|--------|
| `gts.cf.core.events.consumer_group.v1~vh.votehub.results.engine.v1` | Results Engine | ballots, elections.lifecycle |
| `gts.cf.core.events.consumer_group.v1~vh.votehub.notifications.dispatcher.v1` | Notification Manager | elections.lifecycle, elections.invitations, results.outcomes |
| `gts.cf.core.events.consumer_group.v1~vh.votehub.elections.manager.v1` | Election Manager | results.outcomes (reconciled), licensing.plans |

**Interim**: named consumer groups are not built in Event Broker yet; a JOIN to a named
group answers `501` (constructorfabric/gears-rust#5702). Until it lands, each gear
creates an anonymous group (`POST /v1/consumer-groups`) under its service principal on
first start, stores the minted id in its own schema, and reuses it after restarts, as
the broker's API describes for anonymous fleets. Switching to the named id later needs
the stored offsets copied to the new group (*to confirm*). The Results Engine works this
way (`vh_results_consumer_groups`).

The broker fixes the tenants a consumer hears for a while (`streaming.authz_scope_ttl_secs`,
10 seconds in VoteHub's configurations, up to twice that for a new stream; its default is
60). The events of an organization created meanwhile come after the next look. They would be
passed over if the consumer's position were saved first, which happens every 30 seconds; the
default would allow that. The Results Engine finds missed events by comparing
its figures with Election Manager and Ballot Box (`sweep_interval_secs`).

### 4.2 Idempotent consumers and offsets

Delivery is at-least-once, and the SDK states that event ids are not unique across
producers. VoteHub mints a fresh UUIDv4 per event, and each consumer handles an event in
one database transaction that:

1. inserts `processed_events(event_id)` — a conflict means "already applied",
   so the handler commits nothing else and reports success;
2. applies the effect (turnout and tally counters, delivery rows, release-gate state);
3. commits the partition offset in the same transaction through the SDK's
   `LocalDbOffsetManager` (`CommitOffsetInTx`, table `evbk_consumer_offsets`).

On restart the SDK loads the stored positions, SEEKs and resumes; redelivered events hit
`processed_events` and are skipped. This is the recovery demo (DESIGN §8.3).

```mermaid
sequenceDiagram
    participant EB as Event Broker delivery
    participant RE as Results Engine
    participant DB as vh_results
    EB->>RE: event accepted (id E, partition p, sequence s)
    RE->>DB: BEGIN
    RE->>DB: INSERT processed_events(E) — conflict ⇒ COMMIT, done
    RE->>DB: UPDATE turnout / tallies; mark election dirty
    RE->>DB: commit offset (p, s)
    RE->>DB: COMMIT
```

On `elections.closed`, Results Engine waits up to ten seconds for the events of the last
ballots, then compares its totals with Ballot Box and counts the stored ballots if they
differ (DESIGN §8.2).

### 4.3 Publishing now

Election Manager is the first producer. Its outbox delivers `elections.lifecycle` and
`elections.invitations` as the gear's service identity. Ballot Box delivers
`ballot_box.ballots` and the Results Engine `results.live` and `results.outcomes` in the
same way; on Postgres they share the outbox tables, each with its own queue. The broker asks the PDP twice per
event: may this identity publish in the event's tenant, and may it publish this event type.
An event refused by the PDP goes to the outbox's dead letters
(`toolkit_outbox_dead_letters`) and is not retried, while the request that caused it has
already succeeded. `testing/e2e/events.py` therefore checks both stores.

## 5. Live updates to browsers

### 5.1 Coalesced live topic

Results Engine does not forward each acceptance. A counter transaction marks the election
dirty; a flusher runs every 250 ms and, for each dirty election, reads the counters and
enqueues one update per applicable type in one transaction, with the election's `seq`
incremented. That bounds the stream to **at most 4 updates per second per election**,
each carrying **absolute figures**, so 10,000 ballots in minutes do not flood browsers
(VH-NFR-PERF-002). `seq` is stored with the counters so it keeps increasing across
restarts (DESIGN §7.3). With replicas, the election's `revision` lets one flusher win.

### 5.2 Audiences per event type

Who may consume a type is an RBAC consume permission on the event type, checked by the
broker's PDP calls (DESIGN §8.5):

| Event type (suffix after `gts.cf.core.events.event.v1~`) | Audience | Ownership filter | When published |
|----------------------------------------------------------|----------|------------------|----------------|
| `vh.votehub.results.turnout_updated.v1~` | election_manager, observer, tenant_admin | `entire_tenant` | every election |
| `vh.votehub.results.tally_updated.v1~` | election_manager, observer, tenant_admin | `entire_tenant` | non-secret elections only |
| `vh.votehub.results.public_tally_updated.v1~` | voters of the tenant | `entire_tenant` | non-secret elections with `live` visibility |
| `vh.votehub.elections.invited.v1~`, `vh.votehub.results.released_to_voter.v1~` | the addressed user | `entire_tenant`, constrained by the PDP to `owner_id` = subject | per eligible voter |

The broker does not ask the PDP per event: it asks at JOIN, again at stream open, and on
a refresh before each scope window expires (`streaming.authz_scope_ttl_secs`), then
decides each event from the cached scope. A revoked grant takes effect within one
window (Event Broker DESIGN §3.2 "Consume Authorization").

### 5.3 Browser subscription

The SPA's `useLiveElection(id)` hook (DESIGN §13) runs this sequence through the
api-gateway. Event Broker registers its routes under `/event-broker/v1/…`, so with the
gateway prefix `/cf` the browser paths are `/cf/event-broker/v1/…` (as in DESIGN §12).

```mermaid
sequenceDiagram
    participant UI as Dashboard (SPA)
    participant RE as Results Engine
    participant EB as Event Broker (via api-gateway)
    UI->>RE: GET /cf/results/v1/elections/{id}/live-state → figures + seq
    UI->>EB: POST /consumer-groups {client_agent} → anonymous group id
    UI->>EB: POST /subscriptions {consumer_group, client_agent, session_timeout, interests}
    UI->>EB: POST /subscriptions/{sid}:seek {topology_version, positions: latest}
    UI->>EB: GET /events:sse?subscription={sid} (fetch stream, Bearer JWT)
    EB-->>UI: topology frame, then event / heartbeat frames
    UI->>UI: apply event if data.seq > current seq
    UI->>EB: DELETE /subscriptions/{sid} on tab close
```

* **Interest**: `topic` = `gts.cf.core.events.topic.v1~vh.votehub.results.live.v1`,
  `types` = the types the role may read, `ownership_filter: entire_tenant`,
  for the caller's organization and those below it. One subscription per tab carries all
  topics the caller's roles may hear, the personal ones included. `only_mine` is not used:
  it misses the events of faculties (PG-18). The PDP answers with one constraint per event
  type instead, and personal types carry `owner_id`.
* **Hidden tabs** leave their subscription after a while and join again when shown.
* **SEEK before streaming**: a stream on a partition without a group cursor answers
  `409 PositionsNotSet`, so the SPA seeks `latest`; earlier figures come from
  `live-state`.
* **Transport**: `@microsoft/fetch-event-source` sends the bearer token in a header
  (the native `EventSource` cannot). Frame kinds are `event`, `heartbeat`, `topology`,
  `control`; a `control` frame with `code: terminal` means re-JOIN.
* **Filter by election**: CEL filters on `subject`
  (`filter.engine` = `gts.cf.core.events.filter.v1~cf.core.expression.cel.v1`) are not
  enforced yet (constructorfabric/gears-rust#5978). Until then the SPA drops events
  whose `subject` is not the open election.
* **Lifecycle**: `session_timeout` `PT30S` (the broker's default) reaps a closed tab's
  subscription; one subscription per open dashboard tab.

### 5.4 Reconciliation with `live-state`

`live-state` returns the figures and the `seq` they correspond to, read in one snapshot.
Updates are absolute, so the SPA keeps the highest `seq` seen, ignores updates with a
lower or equal `seq`, and needs no gap detection: a jump is harmless. After a stream
error, a `404 SubscriptionNotFound`, a terminal frame or a long heartbeat gap, the SPA
refetches `live-state`, re-JOINs, SEEKs and reopens, with exponential backoff
(VH-LIVE-002). While the stream is down, the page asks `live-state` every five seconds. The
"live" indicator shows the stream state.

A manager limited to collections hears no turnout or tally events, because the broker cannot
tell collections apart; their pages ask `live-state` instead, which checks the collection.

### 5.5 Fallback: Results Engine SSE relay

If browser-scale anonymous subscriptions or JOIN filters are not ready for 1.0
([ADR-0016](../ADR/0016-live-dashboards-via-event-broker.md), DESIGN §17 #6), Results
Engine serves `GET /cf/results/v1/elections/{id}/live` as SSE. It is fed by one Event
Broker subscription per Results Engine instance on `results.live`, checks the caller with
the same PEP as `live-state` (which also enforces collection scope and election
visibility), and emits the same event shapes. The SPA switches transport by
configuration; nothing else changes. DESIGN §12 does not list this endpoint yet.

## 6. Configuration and deployment

| Shape | Event Broker topology | Storage backend plugin | Notes |
|-------|-----------------------|------------------------|-------|
| `dev`, `e2e` (`make run`, CI) | standalone, in-process | `cf-gears-sqlite-event-broker-plugin` | SQLite, matching `config/dev.yaml` |
| Desktop (`make demo-*`, `make prod`) | standalone, in-process | `cf-gears-postgres-event-broker-plugin` | in-process cluster provider (`cf-gears-standalone-cluster-plugin`) |
| Kubernetes | cluster: ≥ 2 ingest, ≥ 2 delivery, dispatcher | Postgres (shared durable backend) | Cluster provider (Postgres or Kubernetes plugin); dispatcher affinity routing not built yet (constructorfabric/gears-rust#5552, constructorfabric/gears-rust#5701) |

VoteHub-side settings (per gear `config`): outbox queue partitions; consumer parallelism;
flusher interval (250 ms); live transport for the SPA (`broker` or `relay`). Event
Broker's SSE endpoint is currently served unconditionally; the deployment opt-in its docs
describe is not built (constructorfabric/gears-rust#5984), so VoteHub's configuration
must enable it once it exists.

## 7. Phase-0 state and target

Phase 0 links Types Registry but not Event Broker, ships no schema files, outbox or
consumers. Phase 5 adds the schema files and their registration; phase 6 gives the SPA a
fake MSW stream with the real shapes; phase 7 links `cf-gears-event-broker` and
`cf-gears-event-broker-sdk`, the outbox producers, the consumers with `processed_events`,
and switches the SPA to Event Broker SSE.

Built: the producers of three gears, the consumers of the Results Engine and Notification
Manager, and the SPA's subscription (`apps/web-mock/src/api/live.ts`,
`testing/e2e/live.py`). Open: `plan_changed` of Licensing is neither produced nor consumed
([licensing.md](licensing.md)).

## 8. Testing

* **Schema**: every event a test publishes validates against its registered schema; every
  file under `schemas/` passes `make gts-check`.
* **DB behaviour**: outbox row commits only with the business transaction; duplicate
  delivery leaves counters unchanged; offset and effect commit together.
* **Resilience**: stop Results Engine, cast N ballots, restart, assert turnout = N and
  reconciliation passed (ADR-0011).
* **Live e2e** (phase 8): a vote reaches the manager's chart within 2 s with no HTTP
  polling in the network log; a voter of a non-`live` election cannot JOIN
  `tally_updated` (`403 EventTypeNotAuthorized`); secret elections emit no tally events.
* **Load**: 10,000 ballots on one election; at most 4 updates per second reach a tab.

## 9. Open points

* Named consumer groups (constructorfabric/gears-rust#5702), JOIN filters
  (constructorfabric/gears-rust#5978), SSE opt-in (constructorfabric/gears-rust#5984) and
  the `410` answer for terminated subscriptions (constructorfabric/gears-rust#5977) —
  DESIGN §17 #6.
* Retention "until reconciled + 30 d" cannot be expressed: topic `retention` is one fixed
  ISO 8601 duration. A fixed value for the ballots topic is to be chosen in phase 5.
* `only_mine` matches only events whose `subject_tenant` is the caller's own tenant.
  VoteHub avoids it (§5.3); the fix belongs to the broker (PG-18).
* Event Broker scopes consumption by tenant and event type, not by election: until JOIN
  filters land, collection-scoped managers poll (§5.4), and `public_tally_updated` reaches every voter of the tenant, not only the
  election's snapshot. The relay (§5.5) would enforce both; decide before phase 8.
