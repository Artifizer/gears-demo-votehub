---
status: proposed
date: 2026-12-21
---

# ADR-0011: Results via exactly-once event processing, reconciliation and controlled release

**ID**: `vh-adr-results-exactly-once-and-reconciliation`

## Context and Problem Statement

The issue: show participation while voting is open; after closing, reconcile totals
against accepted ballots, report quorum and let a manager release the tally; pause the
Results Engine, accept votes, restart it to show catch-up without double counting.

## Decision Drivers

* Event Broker delivers at least once; counting must happen once.
* Secret ballots must not stream choices (ADR-0006).
* Released numbers must be provably consistent with accepted ballots.

## Considered Options

1. **Event-driven counters with a processed-events table + reconciliation at close +
   explicit release.**
2. Compute everything on read from Ballot Box (no events).
3. Counters updated by Ballot Box in the voting transaction.

## Decision Outcome

Chosen option 1.

* Results Engine consumes `ballot.accepted`; per event, one transaction inserts
  `processed_events(consumer, event_id)` (conflict → skip) and updates turnout (and live
  tallies for open elections).
* On close it drains up to the closing offset, counts sealed ballots (secret), compares
  its totals with Ballot Box's counts and stores `reconciliation_status`; quorum is
  evaluated against the frozen eligibility count.
* Election Manager allows `release` only when reconciliation passed; release publishes
  results to voters and webhooks.

### Consequences

* Good: the restart demo shows catch-up; reconciliation is a visible correctness check.
* Bad: turnout is eventually consistent (seconds); acceptable for dashboards.

### Confirmation

Resilience test: stop the engine, cast N ballots, restart, assert turnout = N and
reconciliation = passed; inject duplicate deliveries, assert no change.

## Traceability

#6713 "Live turnout and controlled results", "Recovery and integrations"; DESIGN §8.2–8.3.
