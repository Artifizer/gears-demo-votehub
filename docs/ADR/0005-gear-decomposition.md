---
status: proposed
date: 2026-12-21
---

# ADR-0005: Decompose the voting domain into Election Manager, Ballot Box, Results Engine and Notification Manager

**ID**: `vh-adr-gear-decomposition`

## Context and Problem Statement

The issue names four custom gears. Should VoteHub follow that split, merge them, or cut
differently (surveys / voting / results / backoffice as in an earlier draft)?

## Decision Drivers

* The recovery demo needs the Results Engine to stop and restart independently of
  ballot acceptance.
* Secret ballots are easier to protect when the component that knows *who* voted is
  separate from the one that counts *what* was chosen.
* Each gear must run in-process or as its own service (C3).
* Outbound integrations should not sit on the voting path.

## Considered Options

1. **Four gears as in the issue** (+ method plugins, licensing, product admin).
2. One "voting" gear with internal modules.
3. Earlier draft: surveys, voting, results, backoffice.

## Decision Outcome

Chosen option 1:

| Gear | Owns | Never does |
|------|------|------------|
| Election Manager | definitions, window, eligibility snapshot, quorum rule, lifecycle, release | store ballots |
| Ballot Box | acceptance, uniqueness, participation, sealed choices | compute results |
| Results Engine | turnout, tallies, reconciliation, quorum evaluation, snapshots | accept ballots |
| Notification Manager | messages and webhooks via OAGW + CredStore, delivery history | touch ballots |

Plus: voting-method plugins (ADR-0013), `vh-licensing` (ADR-0007), `vh-product-admin`
(ADR-0003), and `vh-onboarding` for self-service sign-up (ADR-0018).

### Consequences

* Good: matches the issue's vocabulary; clean failure domains for the demo.
* Good: the secret-ballot boundary follows a gear boundary.
* Bad: more contracts and events than a single gear; mitigated by toolkit-contract.

### Confirmation

Dependency graph in DESIGN §5 has no cycles; each gear has its own Helm chart and runs
OoP in the Kubernetes e2e.

## Traceability

#6713 gears table "Custom gear" rows; DESIGN §5.
