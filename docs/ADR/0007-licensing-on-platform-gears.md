---
status: proposed
date: 2026-12-21
---

# ADR-0007: Licensing tiers on platform License and Quota Enforcement

**ID**: `vh-adr-licensing-on-platform-gears`

## Context and Problem Statement

VoteHub sells three tiers — Show of Hands (25 voters / 1 active election), Town Hall
(200 / 2, secret ballots), Referendum (10,000 / 10, secret ballots). The platform has
License Resolver / License Enforcement (grants: "is this resource licensed to this
subject") and Quota Resolver / Quota Enforcement (budget arbitration). Where do the
catalog, the per-account plan and the checks live?

## Decision Drivers

* Platform first (ADR-0001), and the License Page needs a human catalog (names, prices,
  comparisons) the platform does not model.
* `voters_per_election` must be enforced atomically on the voting hot path.
* Plan changes must not rewrite existing elections downward.

## Considered Options

1. **Thin `vh-licensing` catalog gear projecting onto platform gears**: features via
   License Enforcement, account caps via Quota Enforcement, per-election voter limit
   snapshotted and enforced by Ballot Box.
2. Own licensing gear with its own ledger and counters for everything.
3. Platform gears only, catalog hard-coded in config of each gear.

## Decision Outcome

Chosen option 1.

| Item | Mechanism |
|------|-----------|
| Catalog, account plan, License API | `vh-licensing` (`config/licensing.yaml`, `account_plans`) |
| `secret_ballots` feature | License Enforcement grant per account; Election Manager asks License Resolver `is_licensed` when scheduling or opening (from draft) a secret election |
| `active_elections` | Quota Enforcement allocation quota per account; Election Manager debits on schedule or open-from-draft, returns on close/unschedule (allocation charges, not time-bounded leases) |
| `voters_per_election` | snapshotted on the election at scheduling or opening; Ballot Box conditional counter |
| Plan change | `vh-licensing` updates the grant and the cap, emits `gts.cf.core.events.event.v1~vh.votehub.licensing.plan_changed.v1~`; Election Manager raises voter limits of scheduled/open elections |

Downgrades are never blocked and never delete or close anything. Quota Enforcement refuses
a cap below the amount in use, so a downgrade sets the cap to `max(new limit, in use)` and
lowers it as units return (DESIGN §17 item 9).

### Consequences

* Good: demonstrates License and Quota Enforcement with a real product catalog on top.
* Risk: if a platform gear cannot express a rule in time for the demo, `vh-licensing`
  implements that rule behind the same SDK and the gap is filed upstream (DESIGN §17).

### Confirmation

E2E: Show of Hands cannot schedule a second election (429) or a secret election (403);
the 26th voter is refused (429); upgrading lets both through.

## Traceability

PRD §10 (and decisions D1, D2, D8); DESIGN §10.
