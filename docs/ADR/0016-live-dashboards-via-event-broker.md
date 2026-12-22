---
status: proposed
date: 2026-12-21
---

# ADR-0016: Live dashboards through Event Broker server-sent events, with GTS-registered topics

**ID**: `vh-adr-live-dashboards-via-event-broker`

## Context and Problem Statement

Election charts must update as soon as votes are accepted (PRD VH-LIVE-001…006), and
VoteHub should show Event Broker and Types Registry doing that work rather than a
product-specific push channel. How do updates reach the browser?

## Decision Drivers

* Use the platform: Event Broker already offers subscriptions and a `text/event-stream`
  transport (`GET /v1/events:sse`) with per-tenant, per-type authorization.
* Never stream ballots or voters; secret elections stream turnout only.
* 10,000 votes in minutes must not flood browsers.
* Topic and event contracts must be discoverable and validated (GTS + Types Registry).

## Considered Options

1. **Browser subscribes to Event Broker directly** (through the api-gateway) to a
   `results.live` topic fed by the Results Engine with aggregated, coalesced figures.
2. **Results Engine SSE/WebSocket relay**: the engine consumes events and pushes to
   browsers from its own endpoint.
3. **Polling** the results API every few seconds.

## Decision Outcome

Chosen option 1.

* Results Engine publishes `turnout_updated`, `tally_updated` (non-secret) and
  `public_tally_updated` (elections with `live` visibility) to
  `gts.cf.core.events.topic.v1~vh.votehub.results.live.v1`, at most 4 per second per
  election, each with absolute figures and a monotonic `seq`.
* The SPA loads `GET /cf/results/v1/elections/{id}/live-state`, JOINs an anonymous
  consumer group with an interest on that topic (types, `entire_tenant`, CEL filter on
  `subject`), and reads `events:sse` with a fetch stream carrying the bearer token.
* Who may consume which type is an RBAC permission on the event type; Event Broker asks
  the PDP at JOIN, at stream open and on a TTL refresh, and decides each event from that
  cached scope (tenant and event type).
* All VoteHub topics and event types are GTS types/instances shipped as schema files and
  registered in Types Registry at gear start (DESIGN §11.1).
* Personal live notifications (new election sent to me, results released to me) use
  `subject_owner` and `ownership_filter: only_mine` on the same mechanism.

**Fallback** (option 2, same event shapes): if browser-scale anonymous subscriptions or
JOIN filters (gears-rust#5978, #5702) are not ready for 1.0, the Results Engine exposes
`GET /cf/results/v1/elections/{id}/live` as SSE, fed by its own Event Broker
subscription. The SPA switches by configuration.

*Phase-7 note:* built on Event Broker, without the relay. `only_mine` is not used (PG-18):
the PDP limits personal events to their `owner_id`. JOIN filters are missing, so the SPA
filters by election, and managers limited to collections poll `live-state` instead.

### Consequences

* Good: the demo shows producer → broker → consumer → broker → browser, live; no
  VoteHub push infrastructure.
* Good: access rules for live data are the same PDP rules as for everything else.
* Bad: one broker subscription per open dashboard tab; acceptable at demo scale, to be
  measured in the load test.

### Confirmation

E2E: cast a vote, the manager's chart updates within 2 s with no HTTP polling in the
network log; a voter of a non-`live` election cannot JOIN `tally_updated`; secret
elections emit no tally events; schema test: every published event validates against
its registered GTS schema.

## Traceability

PRD §8 VH-LIVE-*; DESIGN §8.5, §11, §13.
