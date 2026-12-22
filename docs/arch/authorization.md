# Authorization

| | |
|---|---|
| Status | Draft (phase 3) |
| Design | [DESIGN §6.3](../DESIGN.md#63-roles-rbac), [§6.4](../DESIGN.md#64-product-administration), [§6.6](../DESIGN.md#66-groups-and-sending-elections-to-groups), [§12](../DESIGN.md#12-api-surface); [ADR-0003](../ADR/0003-product-administration-from-root-tenant.md), [ADR-0004](../ADR/0004-authorization-rbac-and-resource-groups.md), [ADR-0017](../ADR/0017-groups-on-resource-group.md) |
| Requirements | VH-ROLE-001…004, VH-AZ-001, -002, -004, VH-COL-001, -002, VH-NFR-SEC-004 ([PRD §2](../PRD.md#2-personas-and-roles), [§6.3](../PRD.md#63-authorization)) |

## 1. Purpose and scope

How VoteHub decides who may do what: the built-in roles, how they are inherited across
the tenant tree, how election managers are limited to election collections, the policy
enforcement point (PEP) every endpoint calls, and the full policy table. It also states
what runs today (phase 0) and what runs until platform RBAC ships.

Out of scope: authentication (`authentication.md`), the tenant tree itself
(`multi-tenancy.md`), user groups and eligibility snapshots (`users-and-groups.md`),
product administration details ([product-administration.md](product-administration.md)).

## 2. Model

### 2.1 Roles

Roles are platform RBAC roles, defined in configuration, assigned to users or to user
groups (Resource Group, AM's user-group type) **at a tenant**, and inherited by the
tenant's sub-tenants.

| Role | Assigned at | Summary |
|------|-------------|---------|
| `tenant_admin` | university or faculty | sub-tenants, users, groups, role assignments, collections, webhooks, licence plan; all elections of the subtree |
| `election_manager` | university or faculty, **scoped to collections** | create, edit, schedule, open, close, release elections of the assigned collections |
| `voter` | university or faculty (usually through a group) | see and vote in elections whose eligibility snapshot contains the user |
| `observer` | university or faculty | read elections, live turnout, results; no changes |
| `auditor` | university or faculty | read audit records, event history, webhook deliveries; never ballot choices |
| `product_admin` | root tenant only | Product Admin panel: read and edit metadata across tenants |
| `product_support` | root tenant only | Product Admin panel, read-only |

Rules (PRD §2):

* **An administrative role alone grants no vote** (VH-ROLE-001). Casting needs the
  `cast` permission, which only `voter` holds, **and** membership in the election's
  frozen eligibility snapshot. The two checks are independent: the PDP answers the
  first, Ballot Box the second (§3.3).
* **Inheritance goes down only** (VH-ROLE-002): a role at Northbridge University applies
  in its Faculty of Engineering; a role at the faculty does not apply at the university
  or in a sibling faculty.
* **Barriers** (VH-AZ-002): top-level tenants are isolation barriers. Neither a sibling
  university nor the root sees into them through tenant APIs. Product roles cross
  barriers only for `gts.vh.votehub.admin.*` resource types (VH-ROLE-004, §3.4).
* Roles combine: a user who is both `observer` and `voter` gets the union of both rows.

### 2.2 Election collections (manager scope)

Every election belongs to exactly one collection (VH-COL-002), a Resource Group group of
type `gts.cf.core.rg.group.v1~vh.votehub.elections.collection.v1~` whose members are
elections (`gts.vh.votehub.elections.election.v1~`). The election row stores the
collection as `collection_group_id` (DESIGN §7.1). An `election_manager` assignment names
one collection or none, which means all; for several collections there are several
assignments. The PDP turns it into a constraint on the collection (§3.2). An election
created without a collection goes to the account's collection *General*, which Election
Manager creates on demand. A
`tenant_admin` is not collection-scoped (VH-ROLE-003).

### 2.3 Permissions as GTS instances

A permission is (resource type, action). Each gear declares its permissions as
instances of the platform's canonical permission type `gts.cf.toolkit.authz.permission.v1~`
(gears-rust `docs/arch/authorization/PERMISSION_GTS_TYPE.md`, `toolkit_gts::AuthzPermissionV1`)
and registers them in Types Registry at start, so RBAC and the admin UI can list them.
Example: `gts.cf.toolkit.authz.permission.v1~vh.votehub.elections.election_open.v1`
(resource type `gts.vh.votehub.elections.election.v1~`, action `open`). Actions are
lowercase snake_case.

## 3. How it works

### 3.1 The PEP call

Every VoteHub endpoint is the REST projection of a toolkit-contract method, and every
method asks the AuthZ Resolver before touching data (#5448 C2). VoteHub uses the SDK's
`PolicyEnforcer` (`authz-resolver-sdk/src/pep/enforcer.rs`):

1. The gear declares its resource types once, with the PEP properties the PDP may
   constrain: `ResourceType::from_static("gts.vh.votehub.elections.election.v1~", &[OWNER_TENANT_ID, RESOURCE_ID, "collection_id"])`.
2. Per call: `access_scope_with(ctx, &ELECTION, "open", Some(id), &AccessRequest::new()…)`.
   Point operations prefetch the row's `owner_tenant_id` and pass it as a resource
   property; lists set `allow_empty_scope(true)` so that "permitted but nothing visible"
   is an empty page, not `403`.
3. The resolver sends an AuthZEN-style `EvaluationRequest` (subject, action, resource,
   context with `tenant_context`, `capabilities`, `supported_properties`,
   `require_constraints`) to the active PDP plugin and gets an `EvaluationResponse`
   (`decision`, `constraints`, `deny_reason`).
4. The compiler turns constraints into an `AccessScope`; repositories read and write
   only through the secure ORM (`toolkit_db::secure`, entities derive `Scopable`), so
   every SQL statement carries the scope.

```mermaid
sequenceDiagram
    participant C as Caller (SPA)
    participant G as api-gateway + AuthN
    participant S as VoteHub gear (PEP)
    participant Z as AuthZ Resolver
    participant P as PDP plugin (RBAC)
    participant DB as secure ORM / Postgres
    C->>G: POST /cf/elections/v1/elections/{id}:open (Bearer)
    G->>S: request + SecurityContext
    S->>DB: prefetch owner_tenant_id (allow_all, internal)
    S->>Z: evaluate(subject, "open", election type, owner_tenant_id)
    Z->>P: EvaluationRequest
    P-->>Z: decision + constraints
    Z-->>S: EvaluationResponse
    S->>DB: UPDATE … WHERE <scope> (0 rows ⇒ 404)
    S-->>C: 200 / 403 / 404
```

### 3.2 Constraints VoteHub expects

Constraints are OR'd; predicates inside one constraint are AND'd. Predicate kinds in the
SDK (`constraints.rs`): `Eq`, `In`, `InGroup`, `InGroupSubtree`, `InTenantSubtree`.

| Situation | Expected constraint |
|-----------|---------------------|
| tenant-level role (admin, observer, auditor, voter) | `InTenantSubtree(owner_tenant_id, <assignment tenant>)` or `In(owner_tenant_id, [tenants])` |
| collection-scoped manager | the tenant predicate **and** `In(collection_id, [collection ids])` on the custom property mapped by `#[secure(pep_prop(collection_id = "collection_group_id"))]`, or `InGroup(id, [collection ids])` when the PEP advertises `Capability::GroupMembership` |
| own rows (participations) | `Eq(owner_id, <subject>)` |

The Access gear emits the custom-property form; which one RBAC will emit is **to confirm**
(DESIGN §17 #1). The native `InGroup` form
needs Resource Group's membership table to be reachable from the gear's queries; the
custom-property form needs nothing but the column VoteHub already stores. Election
Manager and the Results Engine declare the property `collection_id`.

Fail-closed behaviour comes from the SDK: deny → `403`; PDP unreachable →
`EvaluationFailed` → `503` (`is_pdp_unavailable()`), otherwise `500`; constraints that
cannot be compiled → `500`. A point operation whose scope matches no row answers `404`,
so another tenant's elections are indistinguishable from missing ones (DESIGN §8.1).

### 3.3 Voting: two independent checks

1. Ballot Box PEP: `gts.vh.votehub.ballot_box.ballot.v1~` / `cast` in the election's
   tenant. Only `voter` holds it.
2. Election Manager SDK: `get_for_voting(election)` in the voter's name, refused outside
   the snapshot.

Either failing yields `403 not_eligible`. A `tenant_admin` who is not a `voter` fails
check 1 even if listed in the snapshot (the snapshot itself already filters on the
`voter` permission at opening, ADR-0017); a `voter` outside the snapshot fails check 2.

### 3.4 Product roles

Product Admin calls the admin contracts of each gear with resource types under
`gts.vh.votehub.admin.*`. Policy grants these only to `product_admin` (all actions) and
`product_support` (`describe`, `list`, `get`) assigned at the root tenant, with a subtree
constraint that ignores self-managed barriers. In today's SDK the barrier mode is part of
the request (`TenantContext.barrier_mode`, `BarrierMode::Ignore`) and `tr-authz-plugin`
honours it as sent; the target policy must therefore refuse `barrier_mode: ignore` for
every resource type outside `gts.vh.votehub.admin.*` and every role other than the two
product roles (**to confirm** with RBAC, DESIGN §17 #1). Product roles hold no row in
the tenant policy table below, so they see nothing through tenant APIs (VH-ROLE-004).

## 4. Policy table

Resource types are VoteHub GTS types (vendor `vh`, package `votehub`, namespace of the owning gear). "Admin"
= `tenant_admin`, "Manager" = `election_manager` (collection-scoped), "Obs." =
`observer`, "Aud." = `auditor`. Every row is limited to the caller's tenant subtree.

| Endpoint (DESIGN §12) | Resource type | Action | Roles |
|-----------------------|---------------|--------|-------|
| `GET /elections`, `GET /elections/{id}` | `gts.vh.votehub.elections.election.v1~` | `list`, `get` | Admin, Manager, Obs., Aud. |
| `GET /me/elections`, voting-panel intro | `gts.vh.votehub.elections.election.v1~` | `list_eligible`, `get_eligible` | `voter` (Election Manager joins the snapshot) |
| `POST /elections` | `gts.vh.votehub.elections.election.v1~` | `create` | Admin, Manager (target collection) |
| `PATCH`, `DELETE /elections/{id}` (a scheduled or open election takes a new title, description and end time only) | `gts.vh.votehub.elections.election.v1~` | `update`, `delete` | Admin, Manager |
| `:schedule`, `:unschedule`, `:open`, `:close`, `:release` | `gts.vh.votehub.elections.election.v1~` | `schedule`, `unschedule`, `open`, `close`, `release` | Admin, Manager |
| `GET /elections/{id}/eligibility` | `gts.vh.votehub.elections.eligibility.v1~` | `get` (count) / `list` (members) | count: Admin, Manager, Obs.; list: Admin, Manager |
| `GET /elections/{id}/ballot-form` | `gts.vh.votehub.ballot_box.ballot_form.v1~` | `get` | `voter`, Admin, Manager (preview) |
| `POST /elections/{id}/ballots` | `gts.vh.votehub.ballot_box.ballot.v1~` | `cast` | `voter` **and** in snapshot |
| `GET /me/participations` | `gts.vh.votehub.ballot_box.participation.v1~` | `list` | any user in their own tenant, `voter` where the role applies; Ballot Box reads the caller's rows only. Target: constraint `Eq(owner_id, subject)` |
| `GET /elections/{id}/live-state`, `/turnout`; `GET /turnout` | `gts.vh.votehub.results.turnout.v1~` | `get` | Admin, Manager, Obs. |
| `GET /elections/{id}/results` (released) | `gts.vh.votehub.results.result.v1~` | `get` | everyone who may `get` or `get_eligible` the election |
| `GET /elections/{id}/results` (before release) | `gts.vh.votehub.results.result.v1~` | `get_unreleased` | Admin, Manager, Obs. |
| `GET /overview` | `gts.vh.votehub.results.overview.v1~` | `get` | Admin, Manager, Obs. |
| `POST /elections/{id}/exports` | `gts.vh.votehub.results.export.v1~` | `create` | Admin, Manager |
| `GET /webhooks`, `GET /webhooks/{id}` | `gts.vh.votehub.notifications.webhook.v1~` | `list`, `get` | Admin |
| `POST`, `PATCH`, `DELETE /webhooks…`, `:test` | `gts.vh.votehub.notifications.webhook.v1~` | `configure` | Admin |
| `GET /deliveries` | `gts.vh.votehub.notifications.delivery.v1~` | `list` | Admin, Aud. |
| `GET /messages` | `gts.vh.votehub.notifications.message.v1~` | `list` | Admin, Aud. |
| `GET /catalog` | `gts.vh.votehub.licensing.catalog.v1~` | `get` | any authenticated user |
| `GET /license` | `gts.vh.votehub.licensing.license.v1~` | `get` | Admin, Manager, Obs. (usage and slot indicator, VH-TA-001, -013) |
| `PUT /license` | `gts.vh.votehub.licensing.license.v1~` | `update` | Admin of the **top-level** tenant (the account) |
| audit and event history | `gts.vh.votehub.audit.record.v1~` | `list` | Admin, Aud. |
| Product Admin API | `gts.vh.votehub.admin.*` | `describe`, `list`, `get` / `update` | `product_admin`, `product_support` (read) at root |
| `POST /invitations`, `POST /github-imports`, `POST /github-imports/{id}/invitations` | `gts.vh.votehub.onboarding.invitation.v1~` | `create` | Admin |
| `POST /signups`, `/signups/social`, `GET /config` | — | — | anonymous (no PEP; rate-limited, ADR-0018) |

Notes:

* `list_eligible` / `get_eligible` (now in DESIGN §6.3): the PDP
  cannot see snapshots, so the voter path is a separate action whose implementation adds
  the snapshot join, while staff use `list` / `get`.
* `get_unreleased` refines DESIGN §6.3's unreleased-result row; `tenant_admin` is added
  because admins release results (VH-TA-004).
* Platform resources (tenants, users, groups, role assignments, collections as Resource
  Group groups) are protected by the platform gears' own PEPs; VoteHub adds no wrapper
  (DESIGN §12). Their role mapping is part of the RBAC configuration (§5).
* Event Broker publish and consume rights per event type are RBAC rules too
  (DESIGN §11): a dashboard subscription to `results.live` needs the turnout `get`
  permission; personal events need only `voter` and are limited to `owner_id`. The Access
  gear answers a subscription with one constraint per event type.
* `product_admin` and `product_support` also read Resource Group groups and role
  assignments, for the collections and users of the panel.

## 5. Configuration

Target (RBAC). RBAC's configuration format is not published yet; the shape below is
illustrative and will follow the RBAC gear (gears-rust#4320, #6334):

```yaml
gears:
  authz-resolver:
    config:
      vendor: "constructorfabric"
  # rbac plugin: built-in roles, each a list of permission instances
  #   tenant_admin:      [all VoteHub tenant permissions]
  #   election_manager:  [election_*, eligibility_*, export_create, …]  (collection-scopable)
  #   voter:             [election_list_eligible, election_get_eligible, ballot_cast, …]
```

Interim PDP (`config/*.yaml`):

```yaml
gears:
  api-gateway:
    config: { auth_disabled: false }
  authz-resolver:
    config: { vendor: "constructorfabric" }
  access:
    config:
      vendor: "constructorfabric"
      priority: 10
      # Assignments no API can make or withdraw.
      bootstrap_assignments:
        - subject_id: "00000000-7668-5b42-9538-61646d696e00"   # platform.admin
          tenant_id: "00000000-df51-5b42-9538-d2b56b7ee953"
          role: product_admin
        - subject_id: "00000000-7668-5b42-9538-656c65637469"   # Election Manager itself
          tenant_id: "00000000-df51-5b42-9538-d2b56b7ee953"
          role: election_service
        - subject_id: "00000000-7668-5b42-9538-62616c6c6f74"   # Ballot Box itself
          tenant_id: "00000000-df51-5b42-9538-d2b56b7ee953"
          role: ballot_service
        - subject_id: "00000000-7668-5b42-9538-726573756c74"   # Results Engine itself
          tenant_id: "00000000-df51-5b42-9538-d2b56b7ee953"
          role: results_service
        - subject_id: "00000000-7668-5b42-9538-6e6f74696679"   # Notification Manager itself
          tenant_id: "00000000-df51-5b42-9538-d2b56b7ee953"
          role: notification_service
        - subject_id: "00000000-7668-5b42-9538-7061646d696e"   # Product Admin itself
          tenant_id: "00000000-df51-5b42-9538-d2b56b7ee953"
          role: product_admin_service
```

## 6. Interim state vs. target

| Aspect | Interim (phase 6, until RBAC ships) | Target |
|--------|-------------------------------------|--------|
| PDP | `vh-access`, an AuthZ Resolver plugin | RBAC plugin |
| Role matrix | `gears/access/vh-access/src/domain/policy.rs` | RBAC built-in roles |
| Assignments | table `vh_access_role_assignments`: role × (user or group) × tenant; product roles in configuration only | RBAC assignments |
| Collections | an optional `collection_id` on an `election_manager` assignment; collections are Resource Group groups | Resource Group + RBAC scope |

**The Access gear** (`gears/access`) answers every PEP call:

1. it collects the caller's assignments, direct and through their groups and those groups'
   parents;
2. it keeps those whose role allows the action on the resource type, at the requested
   tenant or one of its ancestors. A self-managed tenant is a barrier that only the roles
   of the root tenant cross;
3. it returns the tenants as constraints. For Account Management's types the constraint is
   offered twice, on `id` and on `owner_tenant_id`, because AM accepts only one of them per
   type.

Its own API serves Vote Admin: `GET /cf/access/v1/me` (roles per tenant with the tenant's
type, and the caller's groups), `GET/POST /role-assignments` and
`DELETE /role-assignments/{id}`. A `platform_operator` grantee, assignable only by
configuration, is the identity Onboarding provisions with. `election_service`, configured the
same way, is Election Manager's own identity: it reads groups, memberships, role holders and
the licence of every organization, takes active-election units and publishes election events,
and nothing else. `ballot_service` is Ballot Box's: it publishes accepted ballots. `results_service` is the
Results Engine's: it reads elections, their voters and stored ballots, consumes the events of
both gears and publishes its own; no other role may read stored ballots. `notification_service`
is Notification Manager's: it reads elections, results and addresses, keeps webhook secrets
and consumes events. `product_admin_service` finishes interrupted edits of admin resources.
`platform_operator` also creates the demo elections.
 For an event type the PDP takes the event's tenant from `owner_tenant_id`,
which must be within the publisher's reach: the broker sends the publisher's own tenant as
the context. The PEP code of other gears does
not change when RBAC replaces the plugin; the role screens then move to RBAC's API.

## 7. Testing

| Test | Proves |
|------|--------|
| Unit: every service method calls the enforcer with the expected (resource type, action) | VH-AZ-004; PEP on every endpoint (#5448 C2) |
| Lint / review: no repository call without a scope | secure ORM everywhere |
| API e2e matrix role × endpoint (Northbridge, Engineering, Southgate users) | the policy table, inheritance (VH-ROLE-002), barriers (VH-AZ-002) |
| API e2e: manager of *Student council* cannot open a *Faculty board* election | collection scope (VH-ROLE-003) |
| API e2e: `tenant_admin` without `voter`, and `voter` outside the snapshot, both get `403 not_eligible` | VH-ROLE-001 |
| API e2e: Southgate election id from a Northbridge user → `404` | tenant isolation on every endpoint (VH-NFR-SEC-004) |
| API e2e: `product_support` sees nothing through tenant APIs | VH-ROLE-004 |
| Unit with a failing PDP double: `503`, never data | fail-closed |

## 8. Open points

* RBAC and AM-owned groups timing and switch-over criteria: DESIGN §17 #1.
* Which constraint form RBAC emits for collections: §17 #1.
* Restricting `barrier_mode: ignore` to product roles in the PDP: §17 #1.
* RBAC configuration format and permission registration: follows gears-rust#4320, #6334.
