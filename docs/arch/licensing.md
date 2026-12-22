# Licensing

| | |
|---|---|
| Status | Draft (phase 3) |
| Design | [DESIGN §10](../DESIGN.md#10-licensing), [§7.5](../DESIGN.md#75-licensing-and-product-admin), [§8.1](../DESIGN.md#81-cast-a-ballot), [§11](../DESIGN.md#11-events), [§17 #2](../DESIGN.md#17-open-design-questions); [ADR-0007](../ADR/0007-licensing-on-platform-gears.md) |
| Requirements | VH-LIC-001…004, -006…010, VH-TA-010, VH-SA-006 ([PRD §10](../PRD.md#10-licensing), decisions D1, D2, D8) |

## 1. Purpose and scope

How VoteHub's three plans are defined, assigned to accounts and enforced: the catalog,
the `vh-licensing` gear, its projection onto platform License Enforcement and Quota
Enforcement, the checks at schedule, open and cast, plan changes, and failure behaviour.
Payment, invoices and trials are out of scope (VH-LIC-013, Later).

## 2. Model

### 2.1 Tiers

An **account** is a top-level tenant (a university); its sub-tenants share its plan.

| | `show_of_hands` | `town_hall` | `referendum` |
|---|---|---|---|
| Name | Show of Hands | Town Hall | Referendum |
| Voters per election | 25 | 200 | 10,000 |
| Active elections per account (scheduled or open) | 1 | 2 | 10 |
| Secret ballots | — | ✓ | ✓ |
| List price (illustrative, no payment) | $0 | $49 / month | $299 / month |

New accounts start on `show_of_hands` (VH-LIC-001). Tenant admins of the account switch
plans at any time, without payment (VH-LIC-002). Product administrators set per-account
**overrides** of limits and features (VH-SA-006); effective values are plan values plus
overrides (VH-LIC-003).

### 2.2 Metrics and features

| Name | Kind | Enforced by | Counted / checked |
|------|------|-------------|-------------------|
| `active_elections` | allocation, per account | Quota Enforcement allocation quota | +1 when an election is scheduled or opened from draft; −1 when it is closed or unscheduled |
| `voters_per_election` | limit, per election | Ballot Box conditional counter | snapshotted as `voter_limit` at schedule or open; checked on every accepted ballot |
| `secret_ballots` | feature | License Enforcement grant, checked through License Resolver | when a secret election is scheduled or opened |

Platform identifiers:

| Item | GTS id |
|------|--------|
| licensed resource (feature) | `gts.cf.core.lic.res.v1~vh.votehub.elections.secret_ballots.v1~` |
| licence subject (account) | `gts.cf.core.lic.subj.v1~cf.core.lic.tenant.v1~` (platform tenant subject) |
| quota metric (gauge) | `gts.cf.core.quota.metric.v1~vh.votehub.elections.active_elections.v1~` |
| quota subject | `gts.cf.core.quota.subj.v1~cf.core.quota.tenant.v1~` |
| quota type | `gts.cf.core.qe.quota_type.v1~cf.core.qe.allocation.v1` |
| enforcement mode | `gts.cf.core.qe.enforcement_type.v1~cf.core.qe.hard.v1` |
| plan event | `gts.cf.core.events.event.v1~vh.votehub.licensing.plan_changed.v1~` on topic `gts.cf.core.events.topic.v1~vh.votehub.licensing.plans.v1` |

The metric is a `gauge` because Quota Enforcement takes allocation quotas only on gauge
metrics (gears-rust `gears/system/quota-resolver/docs/DESIGN.md`). Election Manager
registers the metric and resource types in Types Registry at start.

## 3. How it works

### 3.1 `vh-licensing`

`vh-licensing` (DESIGN §5) owns the catalog, the plan of each account
(`vh_licensing.account_plans`: account_id, plan_id, assigned_by, assigned_at,
overrides) and the License API. It holds **no usage counters**: usage lives in Quota
Enforcement (D8, dropped VH-LIC-012).

SDK contract (`vh-licensing-sdk`, toolkit-contract, in-process and gRPC):

| Method | Used by | Returns / effect |
|--------|---------|------------------|
| `catalog()` | License page, builder hints | plans with names, prices, limits, features |
| `license(account)` | License page, Vote Admin overview | plan, effective limits and features, "custom" marks, usage from Quota Resolver `quota_state` |
| `effective_limits(tenant)` | Election Manager | `voters_per_election`, `active_elections`, features of the tenant's account (resolves the top-level ancestor through Tenant Resolver) |
| `change_plan(account, plan_id)` | `PUT /license` (tenant admin) | assigns the plan, projects it (§3.3), emits `plan_changed` |
| `set_overrides(account, overrides, reason)` | Product Admin (`AdminResourcesV1` update) | same as `change_plan`, audited with the reason |

REST: `GET /cf/licensing/v1/catalog`, `GET/PUT /cf/licensing/v1/license` (DESIGN §12).
Permissions: [authorization.md §4](authorization.md#4-policy-table).

### 3.2 Where each check happens

```mermaid
sequenceDiagram
    participant EM as Election Manager
    participant L as vh-licensing SDK
    participant LR as License Resolver
    participant QE as Quota Enforcement (via Quota Resolver)
    participant BB as Ballot Box
    EM->>L: effective_limits(tenant)
    alt secret election
        EM->>LR: is_licensed(account, secret_ballots)
        LR-->>EM: granted false ⇒ 403
    end
    EM->>QE: debit(active_elections, 1, key "activate:{election}")
    QE-->>EM: denied ⇒ 429 (limit, upgrade link)
    EM->>EM: status scheduled/open, voter_limit = limit (one tx)
    Note over BB: on each cast: UPDATE voter_counters … WHERE accepted < voter_limit — 0 rows ⇒ 429
    EM->>QE: on close / unschedule: return_amount(charge "activate:{election}")
```

| Operation | Checks | Refusal |
|-----------|--------|---------|
| schedule (draft → scheduled) | `secret_ballots` if secret; debit `active_elections` | `403` feature not licensed; `429 resource_exhausted` naming the limit (VH-LIC-004) |
| open from draft | same as schedule | same |
| open from scheduled | none: the allocation and `voter_limit` were taken at scheduling | — |
| cast | `accepted < voter_limit`, atomically in Ballot Box (DESIGN §8.1) | `429` voter limit reached (voting panel state, VH-SP-005) |
| close, unschedule | return the allocation (idempotent by charge) | — |
| builder | `effective_limits` locks secret ballots with an upgrade hint (VH-LIC-007) | — |

Platform calls: `PlatformLicenseResolverApi::is_licensed` with the account's tenant
subject (License Enforcement is the resolver's backend plugin and looks for a tenant
grant covering the resource); `PlatformQuotaResolverApi::debit` and `return_amount`
(gears-rust `gears/system/quota-resolver/quota-resolver-sdk/src/api.rs`). Leases
(`acquire_lease`) are not used: they are time-bounded, while an election stays active for
days. An allocation charge stays returnable for as long as it holds an amount on an
active quota (Quota Enforcement ADR-0011), so the return at close works however long the
election ran. The debit is keyed by election id, so retries after a crash do not double
count.

### 3.3 Projection onto platform gears

On every assignment (new account, plan change, override change) `vh-licensing`, in this
order and with idempotency keys derived from (account, assignment id):

1. writes `account_plans` and the `plan_changed` event in one transaction (outbox);
2. **License Enforcement**: if the effective features include `secret_ballots`, issues a
   root grant to the account (`LicenseEnforcementApi::issue_grant`, `holder_tenant_id` =
   account) unless one is active; otherwise revokes it (`revoke_grant`);
3. **Quota Enforcement**: creates or updates the account's allocation quota for
   `active_elections` (`QuotaManagerApi::create_quota` / `update_quota`, `cap` = effective
   limit).

Steps 2–3 run after commit from the outbox relay and retry until they succeed; the
License page shows "applying" until they have. Onboarding creates the account through
AM and calls `change_plan(account, show_of_hands)` before the first sign-in completes.

### 3.4 Plan changes

* **Upgrade.** Grant and cap rise at once. Election Manager consumes `plan_changed`
  (consumer group `gts.cf.core.events.consumer_group.v1~vh.votehub.elections.manager.v1`)
  and raises `voter_limit` of the account's scheduled and open elections to the new
  value, and Ballot Box's `voter_counters.voter_limit` with it (VH-LIC-006, D2). A voter
  refused for the limit can vote right after the upgrade.
* **Downgrade.** Never blocked, never closes or deletes anything (VH-LIC-008).
  `voter_limit` of existing elections is not lowered. Secret elections already scheduled
  or open stay secret; only new secret elections are refused. Active elections above the
  new cap stay active; new allocations are refused until usage is under the new limit.
* **Catalog edits** (`config/licensing.yaml`) apply to an account at its next plan
  assignment, not retroactively (VH-LIC-003).

Quota Enforcement rejects a cap below the current in-flight amount (`CAP_BELOW_CONSUMED`,
gears-rust `gears/system/quota-enforcement/docs/PRD.md`, "Cap reductions guard"). A
downgrade from 2 active elections to a cap of 1 would therefore fail at step 3. VoteHub
sets the cap to `max(new limit, in-flight)` — no new allocation fits, since in-flight
equals the cap — stores the target in `account_plans`, and lowers the cap towards the
target after each return (on `elections.closed`, and by a periodic reconciler for
unschedules, which emit no event). To close the window between a return and the cap
reduction, Election Manager also refuses a debit when the account's usage
(`quota_state`) is at or above the effective plan limit from `effective_limits`.

### 3.5 Fail-closed

Every check fails closed (VH-LIC-009). If License Resolver, Quota Resolver or
`vh-licensing` errors or times out, schedule and open fail with `503` and a retryable
problem; no election becomes active without a recorded allocation. Ballot Box needs no
remote call to enforce `voter_limit`, so casting does not depend on licensing gears being
up. A failed projection (§3.3) leaves the previous grant and cap in place; the account
never gets more than its last applied plan or the new one.

## 4. Configuration

Proposed catalog file (phase 6 keeps the catalog in the gear's configuration, see §5; a
broken catalog fails boot):

```yaml
version: 1
currency: USD
default_plan: show_of_hands
plans:
  - id: show_of_hands            # lowercase token, stable; stored in account_plans
    name: "Show of Hands"
    positioning: "Try it with one group"
    list_price: { amount: 0, period: month }
    self_service: true
    limits: { voters_per_election: 25, active_elections: 1 }
    features: { secret_ballots: false }
  - id: town_hall
    name: "Town Hall"
    positioning: "For a faculty or association"
    list_price: { amount: 49, period: month }
    self_service: true
    limits: { voters_per_election: 200, active_elections: 2 }
    features: { secret_ballots: true }
  - id: referendum
    name: "Referendum"
    positioning: "For a whole university"
    list_price: { amount: 299, period: month }
    self_service: true
    limits: { voters_per_election: 10000, active_elections: 10 }
    features: { secret_ballots: true }
```

Rules: `limits` and `features` keys are closed sets (the metrics and features of §2.2);
limits are positive integers; exactly one `default_plan`. Overrides in `account_plans`
use the same `limits` / `features` shape, each key optional.

Gear configuration (per environment file):

```yaml
gears:
  vh-licensing:
    config:
      catalog_path: "config/licensing.yaml"
      projection_retry: { initial: "1s", max: "60s" }
```

## 5. Current state vs. target

| Aspect | Now | Target |
|--------|-----|------------------|
| `vh-licensing` | catalog in the gear's configuration (`gears.licensing.config.catalog`; the three tiers are the default), plan per account in `vh_licensing_account_plans`, License API; product administrators set plans and overrides, audited | `plan_changed` event |
| License / Quota gears | linked, no grants and no caps, so every check is denied | plans projected onto them |
| Active elections | `vh-licensing` counts them itself: `POST /active-elections` adds the election if the plan has room, in one conditional update (`429` otherwise); `DELETE` gives it back. Both are idempotent by election id | Quota Enforcement (§3.2) |
| Secret ballots | read from the account's plan; scheduling answers `400` with `SECRET_BALLOTS_NOT_LICENSED` | License Resolver, `403` |
| Upgrade | Election Manager reads the licence of its scheduled and open elections every minute and raises `voter_limit`; it never lowers it | consumer of `plan_changed` (§3.4) |
| `voter_limit` on cast | enforced by Ballot Box in the transaction of the ballot; every ballot brings the counter's limit up to the election's | same |
| License page | plan, catalog, plan change, active elections, largest electorate and ballots cast are live | same |

Election Manager notes in its row that it is about to take a unit before it asks for one. If
a server stops between the two steps, the scheduler finds the note and returns the unit.

The account is the caller's organization: a faculty administrator reads the university's
licence and cannot change it.

## 6. Testing

| Test | Proves |
|------|--------|
| Unit: catalog parsing and validation, effective limits = plan + overrides | VH-LIC-003 |
| E2E: Show of Hands cannot schedule a second election (`429`) or a secret one (`403`) | VH-LIC-004, -007 (ADR-0007 confirmation) |
| E2E: the 26th voter is refused (`429`); after upgrading to Town Hall the same voter is accepted | VH-LIC-006 |
| E2E: Town Hall with 2 active elections downgrades to Show of Hands: accepted; both stay open; a new schedule is `429` until both are closed | VH-LIC-008 |
| E2E: downgrade does not lower `voter_limit` of an open election | VH-LIC-006, D2 |
| DB: concurrent schedules at the cap: exactly one succeeds | allocation is atomic |
| Fault injection: Quota Resolver down ⇒ schedule `503`, election stays draft | VH-LIC-009 |
| E2E: product admin override (e.g. 3 active elections) shows "custom" and is enforced | VH-LIC-010, VH-SA-006 |

## 7. Open points

* Can License Enforcement and Quota Enforcement express the tiers as designed, or does
  `vh-licensing` keep its own counters (ADR-0007 fallback): DESIGN §17 #2. If a platform
  gear cannot express a rule in time, `vh-licensing` implements that rule behind the same
  SDK — a feature table in `account_plans` instead of grants, a conditional counter per
  account instead of the quota — and the gap is filed upstream.
* The downgrade path around `CAP_BELOW_CONSUMED` (§3.4) is a candidate upstream request:
  a "no new allocations above cap" mode for allocation quotas. §17 #2.
* Quota subject and tenant for debits from a faculty (account tenant vs. election
  tenant): to confirm with the Quota Enforcement owners, §17 #2.
* Who may call `issue_grant` and `create_quota` (`vh-licensing`'s service identity and
  its permissions on the platform gears): to confirm, §17 #2.
