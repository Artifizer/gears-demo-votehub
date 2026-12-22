---
status: proposed
date: 2026-12-22
---

# ADR-0019: Elections, polls and surveys are one model with a kind

**ID**: `vh-adr-elections-polls-and-surveys-one-model`

## Context and Problem Statement

Organizations ask their people in three ways: a formal election, a poll, and a survey
with several questions. All three have questions, an audience of groups, a voting window, one
answer per person and aggregated results. Until now everything was called an election, and
the PRD only said that a one-question election is shown as a poll. Do polls and surveys need
gears or tables of their own?

## Decision Drivers

* The demo shows Gears Platform, not three products in one repository.
* Eligibility, secrecy, exactly-once counting and licensing must hold for all three alike.
* People should see words that fit: nobody "votes" in a satisfaction survey.

## Considered Options

1. **One model with a `kind`** (`election`, `poll`, `survey`) that chooses words and defaults.
2. A gear, or tables, per kind.
3. Derive the kind from the settings, for example one question = poll.

## Decision Outcome

Chosen option 1. `kind` is a field of an election in Election Manager. It is chosen in the
draft, frozen once the election is scheduled like the other settings, and `election` when
absent; elections made before it are elections.

* **No backend rule reads `kind`.** Rules follow the explicit settings: `secrecy`, `quorum`,
  `results_visibility`, and `required` of each question. A poll may have a quorum, and a
  survey may be secret.
* The web UI suggests the settings of a new draft from the kind, and never overwrites what
  the manager has set:

  | Kind | Quorum | Results | Questions |
  |------|--------|---------|-----------|
  | `election` | 25 % | after release | required |
  | `poll` | none | live | required |
  | `survey` | none | after release | may be skipped |

* The kind travels with the definition: the ballot form, lists (filter `kind eq 'survey'`),
  the admin resource and webhook payloads (`data.kind`). Event types did not change.
* All kinds count towards `active_elections` and `voters_per_election` (ADR-0007).
* The code, API paths and GTS identifiers keep the name *election* for all three. The
  screens call the area *Voting*, count the three together as *activities*, and otherwise
  name the kind. *Poll* was dropped as the common name, because it is also one of the three.

### Consequences

* Good: polls and surveys get eligibility, secrecy, reconciliation, live results and webhooks
  without new gears.
* Bad: surveys are simple. Free text, sections and conditional questions, saved progress,
  guest links and breakdowns across questions are out of scope (PRD §1.4). Free text needs more
  than a voting method: its answers are not mergeable counts, may identify their author, and
  must fit into Event Broker's event size.
* Later: a kind for committee decisions (approve, reject or abstain on a proposal). It needs a
  pass threshold, which is a rule and so a setting of its own, not a meaning of `kind`.
* Bad: on the smallest plan a poll uses the only active slot.

## Traceability

PRD VH-ELE-010, VH-ELE-011, §1.4, D10; DESIGN §7.1; ADR-0005, ADR-0007, ADR-0013.
