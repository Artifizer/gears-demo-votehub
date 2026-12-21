---
status: proposed
date: 2026-12-21
---

# ADR-0012: Domain events through Event Broker with a transactional outbox

**ID**: `vh-adr-events-and-transactional-outbox`

## Context and Problem Statement

Election lifecycle and ballot acceptance must reach Results Engine and Notification
Manager reliably, even when consumers or the producer restart, and without a ballot
existing without its event (or vice versa).

## Decision Drivers

* No lost events when a consumer restarts (#5448).
* Ballot acceptance and its event must commit atomically.
* Tenant-scoped consumption.

## Considered Options

1. **toolkit-db transactional outbox → Event Broker**, GTS-typed tenant-scoped topics.
2. Publish to Event Broker directly after commit.
3. Direct SDK calls between gears.

## Decision Outcome

Chosen option 1. Producers write events into the outbox in the state-changing
transaction; the outbox relay publishes to Event Broker; consumers commit offsets and are
idempotent by event id. Topics (e.g. `gts.cf.core.events.topic.v1~vh.votehub.elections.lifecycle.v1`) and
event types (e.g. `gts.cf.core.events.event.v1~vh.votehub.elections.opened.v1~`) are GTS types
shipped as schema files and registered in Types Registry; Event Broker validates every
payload against its type. The full list is in DESIGN §11.1; browser consumers are
covered by [ADR-0016](0016-live-dashboards-via-event-broker.md).

### Consequences

* Good: atomicity and replay; demonstrates Event Broker and outbox together.
* Bad: eventual consistency between gears; payload schemas are versioned contracts.

## Traceability

#6713 gears rows Event Broker, `toolkit_db`; DESIGN §11.
