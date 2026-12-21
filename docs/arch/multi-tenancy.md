# Multi-tenancy

| | |
|---|---|
| Status | Draft (phase 3) |
| Design | [DESIGN §3](../DESIGN.md#3-principles-and-constraints), [§6.1](../DESIGN.md#61-tenant-tree), [§6.3](../DESIGN.md#63-roles-rbac), [§6.4](../DESIGN.md#64-product-administration); [ADR-0002](../ADR/0002-identity-and-tenancy-on-account-management.md), [ADR-0003](../ADR/0003-product-administration-from-root-tenant.md), [ADR-0004](../ADR/0004-authorization-rbac-and-resource-groups.md) |
| Requirements | VH-ORG-003, VH-ORG-004, VH-ORG-005, VH-ORG-008, VH-ORG-009, VH-AZ-001, VH-AZ-002, VH-ROLE-002, VH-ROLE-004, VH-AUD-012 |

## Purpose and scope

How VoteHub models organizations as platform tenants: the tenant tree, tenant types and
modes, barriers, how gears read the tree through the Tenant Resolver, and how the phase-0
static tree maps onto the Account Management (AM) tree that replaces it in phase 6.
Users and groups are in [users-and-groups.md](users-and-groups.md); sign-in and the
`SecurityContext` are in [authentication.md](authentication.md); roles and policy rows are
in [authorization.md](authorization.md).

## Model

```mermaid
flowchart TD
    root["VoteHub Platform<br/>type root · product administrators"]
    nb["Northbridge University<br/>type organization · self-managed · account"]
    nbe["Faculty of Engineering<br/>type department · managed"]
    nbs["Faculty of Sciences<br/>type department · managed"]
    sg["Southgate University<br/>type organization · self-managed · account"]
    sgl["School of Law<br/>type department · managed"]
    root --> nb & sg
    nb --> nbe & nbs
    sg --> sgl
```

| Concept | VoteHub meaning | Platform mechanism |
|---------|-----------------|--------------------|
| Tenant | an organization (university, faculty) or the product operator | AM tenant; `TenantInfo` in `tenant-resolver-sdk` |
| Root tenant | *VoteHub Platform*; holds `product_admin` / `product_support` users | AM bootstrap creates the single root (`bootstrap.root_id`) |
| Account | a top-level tenant (direct child of root) and its subtree; holds the licence plan | VoteHub convention; `vh-licensing` keys plans by the top-level tenant id |
| Sub-tenant | a faculty or department | AM child tenant |
| Tenant type | `root`, `organization`, `department` | AM tenant types are GTS types derived from `gts.cf.core.am.tenant_type.v1~` with an `allowed_parent_types` trait |
| Mode | universities **self-managed**, faculties **managed** | `self_managed` flag on the tenant |
| Barrier | a self-managed tenant hides its subtree from its ancestors | `tenant_closure.barrier`; `BarrierMode::Respect` / `Ignore` |

Rules VoteHub relies on:

1. **One root, three levels in the demo.** AM admits deeper trees (default
   `hierarchy.depth_threshold: 10`); VoteHub does not need more than root → organization
   → department, but a department under a department is allowed if the type trait admits
   same-type nesting (to decide in phase 5).
2. **Every business row has one owner tenant** (`owner_tenant_id`) and is read through the
   secure ORM with the scope the PDP returns (VH-AZ-001).
3. **Universities are self-managed** (barrier between root and each university). Sibling
   universities never see each other, and the root does not see into a university through
   tenant APIs (VH-AZ-002, VH-ROLE-004). Product administrators reach tenant metadata only
   through `gts.vh.votehub.admin.*` resources, which the PDP evaluates with barriers
   ignored at the root (ADR-0003).
4. **Faculties are managed**, so roles granted at the university apply in its faculties
   by inheritance; roles granted in a faculty do not flow up or sideways (VH-ROLE-002).
5. **An account is a top-level tenant.** Sub-tenants share its plan and quotas.
   Self-registration creates a new top-level tenant (VH-ORG-003).
6. **Not found, not forbidden.** A tenant (or a record in it) outside the caller's scope is
   reported as `404` (VH-ORG-005); AM's own `get_tenant` already answers `NotFound` for a
   tenant outside the caller's PDP-compiled subtree.

### Tenant types

AM validates the parent/child type pair on every create against the GTS-registered
`allowed_parent_types` trait (gears-rust
`gears/system/account-management/docs/features/feature-tenant-type-enforcement.md`). The
ids below are a **proposal**, to be fixed with the other GTS registrations in phase 5
(`docs/arch/gears.md`):

| Type | Proposed GTS id | Allowed parents | Mode at creation |
|------|-----------------|-----------------|------------------|
| `root` | `gts.cf.core.am.tenant_type.v1~vh.votehub.admin.root.v1~` | none (root) | — |
| `organization` | `gts.cf.core.am.tenant_type.v1~vh.votehub.admin.organization.v1~` | `root` | self-managed |
| `department` | `gts.cf.core.am.tenant_type.v1~vh.votehub.admin.department.v1~` | `organization`, `department` | managed |

AM configures the root type separately (`root_tenant_type.gts_id`); it must be a direct
child of the AM tenant-type envelope.

### Modes and barriers

The barrier semantics are the platform's (gears-rust
`gears/system/tenant-resolver/README.md`, `docs/arch/authorization/TENANT_MODEL.md`):

| Query (from the root, `BarrierMode::Respect`) | Result |
|-----------------------------------------------|--------|
| `get_descendants(root)` | root only: both universities are barriers and are excluded with their subtrees |
| `get_descendants(Northbridge)` | both faculties: a barrier sees its own subtree |
| `get_ancestors(Faculty of Engineering)` | `[Northbridge]`: the barrier is included, traversal stops there |
| `is_ancestor(root, Faculty of Engineering)` | `false` |

Barriers never produce errors; traversal stops and returns truncated results. Whether a
barrier applies is decided per resource type: VoteHub business resources (elections,
ballots, results, webhooks, audit) always respect barriers; only the product-admin
resources use `BarrierMode::Ignore`. Changing a tenant's mode after creation goes through
AM's dual-consent conversion request (`/tenants/{tenant_id}/conversions`); VoteHub does
not offer it in the UI.

## How it works

### Reading the tree

VoteHub gears never read AM tables. They call `TenantResolverClient`
(`get_tenant`, `get_root_tenant`, `get_tenants`, `get_ancestors`, `get_descendants`,
`is_ancestor`) from ClientHub, and the PDP uses the same resolver to compile scopes:

```mermaid
sequenceDiagram
    participant GW as api-gateway
    participant G as VoteHub gear (PEP)
    participant Z as authz-resolver (PDP)
    participant TR as tenant-resolver
    participant P as TR plugin (static → AM)
    GW->>G: request + SecurityContext (subject_tenant_id)
    G->>Z: evaluate (resource type, action, context tenant, BarrierMode)
    Z->>TR: get_descendants / is_ancestor
    TR->>P: same call, plugin chosen by vendor + priority
    P-->>TR: tenants (barrier-aware)
    TR-->>Z: tenants
    Z-->>G: decision + constraints (owner_tenant_id IN …, in_tenant_subtree)
    G->>G: secure ORM applies the scope
```

The resolver gear picks a plugin by `vendor` and lowest `priority`. Phase 0 runs
`static-tr-plugin` (priority 100). Phase 6 enables AM's co-located plugin
(`account-management.config.tr_plugin.enabled: true`), a stateless query facade over AM's
`tenants` and `tenant_closure` tables, and removes the static plugin from the build.

### Acting in a sub-tenant (organization switcher)

A user belongs to exactly one tenant (VH-ORG-008). To act in a faculty, the request names
the **context tenant** and the PEP passes it to the PDP
(`context_tenant_id(...)` with `TenantMode::RootOnly` or `Subtree` on the
`authz-resolver-sdk` request builder); the PDP checks that the caller holds an inherited or
direct role there. The `SecurityContext` itself carries only the subject tenant, so the
token does not change when the user switches. The UI's organization switcher lists the
tenants where the caller holds a role (VH-ORG-009). How the context tenant travels on the
wire (path parameter of tenant-scoped routes vs. a request header) is **to confirm** in
phase 5; see [authentication.md](authentication.md#acting-in-a-sub-tenant).

### Election targeting across the subtree

A university manager may send an election to groups of a faculty (VH-AUD-012): the
election is owned by the university, and group ids are accepted only if
`is_ancestor(election owner, group tenant)` holds or the tenants are equal. Faculties never
target their parent's groups.

## Configuration

Phase 0 (`config/dev.yaml`; `config/docker.yaml` and `config/e2e.yaml` carry the same tree):

```yaml
tenant-resolver:
  config:
    vendor: "constructorfabric"
static-tr-plugin:
  config:
    vendor: "constructorfabric"
    priority: 100
    tenants:
      - id: "00000000-df51-5b42-9538-d2b56b7ee953"
        name: "VoteHub Platform"
        type: root
      - id: "6e6f7274-6862-4000-8000-000000000001"
        name: "Northbridge University"
        type: organization
        self_managed: true
        parent_id: "00000000-df51-5b42-9538-d2b56b7ee953"
      # … Faculty of Engineering and Faculty of Sciences (departments),
      #   Southgate University (self-managed) with its School of Law
```

The root id is toolkit-security's `DEFAULT_TENANT_ID`, the tenant the gateway injects
while `auth_disabled: true`. The static plugin's `TenantConfig` also accepts
`self_managed` (default `false`); the phase-0 tree sets it on both universities, so they
are barriers from phase 0 on, as DESIGN §6.1 requires.

Target (phase 6), keys from `AccountManagementConfig` in gears-rust
`gears/system/account-management/account-management/src/config.rs`:

```yaml
account-management:
  config:
    root_tenant_type:
      gts_id: "gts.cf.core.am.tenant_type.v1~vh.votehub.admin.root.v1~"   # proposal
      idp_provisioning: false            # to confirm with the Keycloak IdP plugin
    bootstrap:
      root_id: "00000000-df51-5b42-9538-d2b56b7ee953"   # keep the phase-0 root id
      root_name: "VoteHub Platform"
    idp:
      required: true
    tr_plugin:
      enabled: true
      vendor: "constructorfabric"
```

Universities and faculties are no longer configuration: `tools/seed` creates them through
AM (`POST /cf/account-management/v1/tenants`, `CreateTenantRequest` with `parent_id`,
`tenant_type`, `self_managed`), and Onboarding creates self-registered organizations the
same way.

### Mapping the static tree onto AM

| Phase-0 static tree | Phase-6 AM tree |
|---------------------|-----------------|
| `type: root` / `organization` / `department` strings | GTS tenant types above, enforced by AM |
| fixed UUIDs in YAML | root keeps `00000000-df51-…` via `bootstrap.root_id`; other ids are chosen by the seed (`child_id` in `CreateTenantRequest`), so the demo ids `6e6f7274-…` and `736f7574-…` can be kept |
| universities `self_managed: true` | universities created with `self_managed: true` |
| tree edited in three config files | tree edited through the AM API and the Vote Admin panel |
| Keycloak users carry `tenant_id` set by the realm import | the Keycloak IdP plugin sets the immutable `tenant_id` attribute when AM provisions a user |

Keeping the ids stable means the Keycloak demo users, seed data and e2e fixtures do not
change at the switch.

## Phase-0 state vs. target

| Aspect | Phase 0 (now) | Phase 6+ |
|--------|---------------|----------|
| Tree source | `static-tr-plugin`, the six tenants of DESIGN §6.1 in YAML | AM + its TR plugin; seed and Onboarding create tenants |
| Barriers | universities self-managed | universities self-managed |
| Requests | all run as the root tenant (`auth_disabled: true`) | subject tenant from the JWT `tenant_id` claim |
| Context tenant | not used | organization switcher → PEP context tenant |
| Tenant types | free strings | GTS types with `allowed_parent_types` |

## Testing

* Unit (phase 0, exists): `every_shipped_config_parses` in
  `apps/votehub-server/src/tests.rs` loads the three configs, including the static tree.
* API e2e (phase 6–7): a Southgate user gets `404` on a Northbridge election (ADR-0002); a
  university admin acts in a faculty through the context tenant; a faculty admin cannot act
  in the university or a sibling faculty (VH-ROLE-002); a root `product_support` user sees
  no Northbridge data through tenant APIs, only through admin resources (ADR-0003).
* Isolation matrix: every VoteHub endpoint × {own tenant, child, parent, sibling account}
  (DESIGN §15).
* Seed check: after `tools/seed`, `get_descendants(root, BarrierMode::Ignore)` returns the
  DESIGN §6.1 tree.

## Open points

* DESIGN §17 (1): RBAC timing; until RBAC lands, inheritance across faculties comes from
  the interim PDP (ADR-0004).
* DESIGN §17 (10): wire format of the context tenant (header vs. path).
* Tenant-type GTS ids and the root type's `idp_provisioning` value — phase 5.
