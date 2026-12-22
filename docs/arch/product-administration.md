# Product administration

| | |
|---|---|
| Status | Implemented (phase 7) |
| Design | [DESIGN §6.4](../DESIGN.md#64-product-administration), [§6.3](../DESIGN.md#63-roles-rbac), [§7.5](../DESIGN.md#75-licensing-and-product-admin), [§12](../DESIGN.md#12-api-surface), [§13](../DESIGN.md#13-frontend); [ADR-0003](../ADR/0003-product-administration-from-root-tenant.md), [ADR-0004](../ADR/0004-authorization-rbac-and-resource-groups.md), [ADR-0002](../ADR/0002-identity-and-tenancy-on-account-management.md) |
| Requirements | VH-SA-001…006, -011, -020, VH-ROLE-004, VH-NFR-SEC-003, -005, -007 ([PRD §5](../PRD.md#5-panels), [§2](../PRD.md#2-personas-and-roles)) |

## 1. Purpose and scope

How the people who run VoteHub as a product — not the universities using it — find and
support any tenant: the root tenant and its roles, the admin-resource contract every
VoteHub gear implements, the access rule that lets product roles cross tenant barriers
for admin resources only, the generated "Django admin" panel at `/product`, the audit of
every write, and what is never visible. Suspend / reactivate (VH-SA-007) is Next and only
noted here.

## 2. Model

### 2.1 Root tenant and product roles

Account Management's root tenant ("VoteHub Platform") is a real tenant. Its users sign
in through the same Keycloak realm as everyone else (ADR-0003 driver: no side door).

| Role (root tenant only) | May |
|-------------------------|-----|
| `product_admin` | `describe`, `list`, `get`, `update` admin resources; change plans and overrides (VH-SA-005, -006) |
| `product_support` | `describe`, `list`, `get` only |

Product roles hold no permission on tenant resource types
([authorization.md §4](authorization.md#4-policy-table)), so they see nothing through the
tenant APIs (VH-ROLE-004). Cross-tenant access goes only through the Product Admin API.

### 2.2 Admin resources

An **admin resource** is a gear's administrative view of one of its record kinds: a
schema, a list, a detail and, where the gear allows it, an update of selected fields.
Each admin resource type is a GTS type in the `admin` namespace, so one access pattern,
`gts.vh.votehub.admin.*`, covers them all. Proposed types:

| Gear | Admin resource type | Content | Editable (`product_admin`) |
|------|---------------------|---------|----------------------------|
| Election Manager | `gts.vh.votehub.admin.election.v1~` | tenant, collection, title, description, kind, status, window, secrecy, quorum, visibility, `voter_limit`, eligible count | title, description |
| Ballot Box | `gts.vh.votehub.admin.ballot_counter.v1~` | per election: accepted count, `voter_limit` | — |
| Results Engine | `gts.vh.votehub.admin.result.v1~` | turnout, quorum outcome, stage, released at; no tallies | — |
| Notification Manager | `gts.vh.votehub.admin.webhook_endpoint.v1~` | tenant, URL, subscribed events, enabled, last delivery status | enabled |
| Notification Manager | `gts.vh.votehub.admin.delivery.v1~` | endpoint, event type, status, attempts, last status code | — |
| Licensing | `gts.vh.votehub.admin.account_plan.v1~` | account, plan, overrides, effective limits, usage | plan, overrides |
| Product Admin | `gts.vh.votehub.admin.audit_record.v1~` | the admin audit (§3.4) | — |

Platform data — tenants, users, groups, role assignments — is not wrapped. The panel
reads it from the Account Management, Resource Group and RBAC APIs directly, under the
same product roles (ADR-0003). Whether those gears' PDP rules let root-tenant product
roles read across barriers is **to confirm** (DESIGN §17 #1).

## 3. How it works

### 3.1 The `AdminResourcesV1` contract

Every VoteHub gear implements `AdminResourcesV1`, defined in `vh-product-admin-sdk`
(phase 5: a plain `async_trait` resolved in process; a toolkit-contract projection for
gRPC follows when a gear first runs out of process, PG-11):

| Method | Request | Response / rule |
|--------|---------|-----------------|
| `describe()` | — | the gear's admin resource types: GTS type id, display name, JSON schema (registered in Types Registry), per field `read_only`, `searchable`, `filterable`, `list_column`; supported actions |
| `list(ctx, type, query)` | OData `$filter`, `$orderby`, `$top`, cursor; `q` free-text search over `searchable` fields | page of items with `owner_tenant_id`; scoped by the PDP |
| `get(ctx, type, id)` | — | one item |
| `update(ctx, type, id, patch, reason, version, key)` | JSON merge patch of editable fields only, non-empty `reason`, optimistic `version`, idempotency `key` | runs the **gear's own domain validation** (the same rules as tenant edits); returns the item and the before/after of changed fields |

Rules every implementation follows:

* The PEP call uses the admin resource type and the action (`describe`, `list`, `get`,
  `update`), never the tenant resource type. `list` uses an empty-scope-tolerant request.
* A patch touching a read-only or unknown field is `400`; a stale `version` is `409`.
* The gear keeps the key of the last edit on the row (`last_admin_edit`), so the same edit
  sent twice is applied once.
* Fields that must never be shown (§3.5) are absent from the schema, not merely hidden.
* An item is a projection built in the gear; no generic database access exists
  (ADR-0003 rejects option 2).

Discovery: each gear publishes its provider as a plugin instance of
`gts.cf.toolkit.plugins.plugin.v1~vh.votehub.admin.resource_provider.v1~` (for example
`gts.cf.toolkit.plugins.plugin.v1~vh.votehub.admin.resource_provider.v1~vh.votehub.elections.admin_provider.v1`),
the same pattern as voting methods (ADR-0013). `vh-product-admin` lists the instances
from Types Registry and resolves each client through ClientHub. A new gear appears in the
panel without changes to Product Admin. Phase 5 ships it: the provider plugin type is
published by `vh-product-admin` (from `vh-product-admin-sdk`), each gear publishes its
instance with its other GTS documents and registers a provider in the `ClientHub` under
that instance's scope. The shared provider (`vh_gear_support::admin`) asks the PDP, checks
fields and versions; a gear adds only its projection and how an edit reaches its rules.

### 3.2 Access

```mermaid
sequenceDiagram
    participant U as product_support (SPA /product)
    participant PA as vh-product-admin
    participant Z as AuthZ Resolver (PDP)
    participant EM as Election Manager (AdminResourcesV1)
    U->>PA: GET /cf/product-admin/v1/resources/{type}?q=council
    PA->>Z: list on gts.vh.votehub.admin.election.v1~ (root tenant, barriers ignored)
    Z-->>PA: permit, InTenantSubtree(owner_tenant_id, root)
    PA->>EM: list(ctx, type, query)
    EM->>Z: PEP list on gts.vh.votehub.admin.election.v1~
    Z-->>EM: permit + constraint
    EM-->>PA: page (metadata only)
    PA-->>U: page
```

Both Product Admin and the owning gear check: Product Admin to fail fast and to scope
cross-gear search, the gear because it is the PEP for its own data (#5448 C2). The PDP
grants `gts.vh.votehub.admin.*` only to the two product roles assigned at the root
tenant, with a subtree constraint that ignores self-managed barriers. Today the barrier
mode is a field of the PEP's request (`TenantContext.barrier_mode`), so the policy must
refuse `ignore` for anyone else ([authorization.md §3.4](authorization.md#34-product-roles)).

### 3.3 The generated panel

The `/product` area of the SPA (DESIGN §13) is generated from `GET /resources` (the
registry, i.e. the union of every gear's `describe()`):

* navigation: one entry per admin resource type, grouped by gear, plus the platform
  entries (tenants, users) and Overview;
* list view: columns from `list_column`, a search box (`q`), filters from `filterable`
  fields, cursor paging;
* detail view: a form rendered from the JSON schema; read-only fields are marked; the
  Save button exists only for `product_admin` and only if the type has editable fields;
* saving opens a **reason** dialog (required, 10–500 characters) and sends `PATCH
  /resources/{type}/{id}` with the reason and version;
* Overview (VH-SA-001): tenants, users, elections active / total, ballots per day,
  sign-ups per day, tenants per plan, from `GET /overview`, which Product Admin builds
  by adding up the figures each gear reports for its own data and the tenants and users
  of Account Management. It keeps no copy, so it needs no events.

REST (DESIGN §12): `GET /resources`, `GET /resources/{type}?q=`,
`GET/PATCH /resources/{type}/{id}`, `GET /overview`, `GET /audit`, under
`/cf/product-admin/v1`. `{type}` is the URL-encoded GTS type id.

### 3.4 Audit

Every product-admin write is audited (VH-SA-005, -011, VH-NFR-SEC-005) in
`vh_product_admin_audit`. No API changes or deletes a record; the gear itself writes to a
row a second time only to settle its outcome:

| Column | Content |
|--------|---------|
| id, at | UUIDv7, timestamp |
| actor_id | subject id of the product administrator |
| action | `update`, also for a plan or its overrides |
| target | admin resource type, resource id and label, owner tenant |
| changes | before/after of the changed fields (never a field outside the schema) |
| reason | the mandatory reason |
| outcome | `pending`, `applied`, `rejected` (with the canonical error) |
| patch, version | what was sent, so that the reconciler can send it again |

A write without a reason is `400` before any call. Flow: Product Admin writes a `pending`
row, calls the gear's `update` with the row id as idempotency key, then sets the outcome.
A crash between the two leaves `pending`; a reconciler re-sends the same idempotent
`update` and settles the row, so no applied change lacks its audit record. It acts with the
gear's own identity (`product_admin_service`), which reaches admin resources and nothing
else. Both product roles read the audit (`GET /audit`, filters: actor, target, type,
outcome, time range).

### 3.5 Never visible

Not even `product_admin` can see, and no admin resource has a field for:

* **ballot choices** — `ballots_open.choices_json`, `ballots_pending`, `ballots_sealed`, unreleased tallies;
  for secret ballots, nothing that links a voter to a sealed ballot (ADR-0006);
* who voted in a particular election (participation lists) — counts only;
* eligibility member lists — counts only;
* **secrets** — webhook credentials and their CredStore references, IdP client secrets,
  Onboarding's service-account secret, tokens, passwords (Keycloak owns credentials).

Automated leak tests scan every admin resource schema and response for these
(VH-NFR-SEC-003, -007).

### 3.6 Bootstrap of the Platform Administrator

1. Account Management bootstraps the root tenant on first start (AM feature
   *platform-bootstrap*: `root_tenant_type`, `bootstrap.root_name`); restarts are no-ops.
2. The initial Platform Administrator user is **pre-provisioned in the IdP** during
   infrastructure setup; AM does not create it (gears-rust
   `gears/system/account-management/docs/PRD.md`). Desktop: the Keycloak realm import
   contains the user, with the password taken from the launcher's environment, not from
   the repository. Kubernetes: the operator creates it, or the Helm values reference an
   existing user.
3. The Access gear's `bootstrap_assignments` give that user `product_admin` at the root
   tenant. No API can make or withdraw such an assignment. How RBAC will do it is to
   confirm with its owners (DESIGN §17 #1).
4. Further product administrators are invited from the panel (VH-SA-020): an AM
   invitation into the root tenant plus an RBAC assignment of a product role, both
   audited.

## 4. Configuration

```yaml
gears:
  vh-product-admin:
    config:
      root_tenant_id: "00000000-df51-5b42-9538-d2b56b7ee953"   # AM root
      service_subject_id: "00000000-7668-5b42-9538-7061646d696e"   # finishes interrupted edits
      audit_reconcile_interval_secs: 30
```

Product roles live in the RBAC configuration with the other built-in roles
([authorization.md §5](authorization.md#5-configuration)).

## 5. State after phase 7 vs. target

| Aspect | Now | Target |
|--------|-----|--------|
| Root tenant, identity | bootstrapped by AM; the Platform Administrator from the realm file signs in to `/product` | same |
| Product roles | Access gear, from configuration | RBAC |
| `vh-product-admin`, `AdminResourcesV1` | registry, search, audited edits, overview, audit; every gear in process | also over gRPC (PG-11) |
| Panel | elections, licences and webhooks through Product Admin, with audited edits; tenants, users and collections read-only from the platform APIs. The screens describe the fields in code (`features/product/registry.tsx`); they are not generated from `describe()` | generated from the registry |

## 6. Testing

| Test | Proves |
|------|--------|
| Contract tests: every gear's `AdminResourcesV1` in-process and over gRPC | C3; uniform contract |
| E2E: `product_support` searches Southgate elections, cannot `PATCH` (`403`) | VH-SA-004, roles (ADR-0003 confirmation) |
| E2E: `product_admin` edits an election title with a reason: change applied, audit row `applied` with before/after | VH-SA-005, -011 |
| E2E: `PATCH` without reason `400`; read-only field `400` | mandatory reason, schema rules |
| E2E: `product_admin` gets nothing from tenant APIs (`/cf/elections/v1/elections`) | VH-ROLE-004 |
| E2E: Northbridge `tenant_admin` calling the Product Admin API gets `403` | product roles only at root |
| Leak test: no admin schema or response contains choices, participation lists, CredStore values or references | VH-NFR-SEC-003, -007 |
| Fault injection: crash after the gear's update ⇒ reconciler settles the `pending` row | no unaudited change |

## 7. Open points

* RBAC timing, the first product-role assignment, cross-barrier rules for admin types
  and for AM / Resource Group reads by root users: DESIGN §17 #1.
* Whether product-admin writes on a tenant's data are also shown in that tenant's audit
  history (`gts.vh.votehub.audit.record.v1~`): not decided; proposed yes, read-only.
