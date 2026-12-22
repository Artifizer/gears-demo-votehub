# Platform gaps found by VoteHub

| | |
|---|---|
| Status | Re-validated 2026-12-21 (see [Re-validation](#re-validation)); estimates added and five items corrected 2026-12-22 (see [Estimates](#estimates)); posted to constructorfabric/gears-rust#6713 for discussion with the gears-rust maintainers |
| Found in | PLAN phase 4: wiring every platform gear of [`docs/arch/gears.md`](arch/gears.md) §1 into `votehub-server` from crates.io, plus a check of the design gaps in [DESIGN §17](DESIGN.md#17-open-design-questions) against the published crates and gears-rust `main` |
| Checked against | crates.io versions pinned in `Cargo.toml` (2026-12-21); gears-rust `main` at `d0ecb8a6a`; issues of milestone [gears-platform-v1.0](https://github.com/constructorfabric/gears-rust/milestone/18) (377 issues) and a keyword search of all gears-rust issues |

This is the list of what the Platform 1.0 gears lack for VoteHub, the demo application
of constructorfabric/gears-rust#6713. Each item says what is missing, why VoteHub needs
it, which component has to change, and whether an upstream issue already covers it.
It replaces the "to be filed" column of [`arch/gears.md` §1.7](arch/gears.md#17-known-gaps).

## Severity

| Severity | Meaning |
|----------|---------|
| **Critical** | A requirement of the scenario posted on constructorfabric/gears-rust#6713 cannot be met on Platform 1.0 gears; the only way around is VoteHub code that replaces the platform function |
| **High** | A workaround exists but weakens a guarantee (security, isolation, recoverability), blocks one deployment shape, or a requirement of the VoteHub PRD beyond that scenario needs VoteHub to replace the platform function |
| **Medium** | Works with a documented workaround or extra configuration that every application would have to rediscover |
| **Low** | Friction: build weight, tooling, documentation |

"Evidence" says how the gap was established: **run** (seen when starting
`votehub-server` in phase 4), **source** (read in the published crate or on `main`), or
**design** (a VoteHub requirement that no gear offers).

## Summary

| ID | Severity | Component | Gap | Upstream issue |
|----|----------|-----------|-----|----------------|
| [PG-01](#pg-01) | Critical | OAGW, License Enforcement SDK, ToolKit OpenAPI registry | OAGW and License Enforcement cannot run in one process: both register an OpenAPI schema named `Window` and the server panics | gears-rust#6876 (filed 2026-12-21) |
| [PG-02](#pg-02) | Critical | RBAC (AuthZ plane) | No role-based PDP: roles, role assignment to users and groups, inheritance down the tenant tree | gears-rust#4320, #6334, #6337 |
| [PG-03](#pg-03) | High | Account Management, AM IdP plugin contract, Keycloak IdP plugin | No self-service sign-up: no user with a verified email and no password, no brokered (social) identity link, no invitation email | gears-rust#6877 (filed 2026-12-21) |
| [PG-04](#pg-04) | High | Account Management, Resource Group | AM-owned user groups, which elections are sent to and roles are granted to | gears-rust#6331, #6375 |
| [PG-05](#pg-05) | High | TR AuthZ plugin, AuthZ Resolver SDK | Any caller is granted barrier crossing (`barrier_mode: ignore`), so crossing cannot be limited to product roles | gears-rust#5830 |
| [PG-06](#pg-06) | High | AuthZ Resolver SDK, ToolKit DB (secure ORM), Account Management | A PEP gear cannot evaluate `in_tenant_subtree` outside AM's database, so university-wide access to faculty elections cannot be scoped | gears-rust#5563 |
| [PG-07](#pg-07) | High | Event Broker | Browser consumers: JOIN filters not enforced, no `410` for terminated subscriptions, SSE opt-in not built, no listen-without-group | gears-rust#5978, #5977; #5984, #6627 (no milestone) |
| [PG-08](#pg-08) | High | Event Broker | Named consumer groups answer `501`, so backend consumers have no stable, restart-safe group | gears-rust#5702 (not in Platform 1.0) |
| [PG-09](#pg-09) | High | CredStore | Vault / OpenBao CredStore plugin not published | gears-rust#4285, #6268 |
| [PG-10](#pg-10) | High | Flight Control, Event Broker, packaging | Largely resolved: Flight Control and Event Broker images and charts are public; the umbrella chart and Cluster's image and chart are not publicly readable | gears-rust#6307, #6308, #5717, #6369 |
| [PG-11](#pg-11) | High | OAGW, Account Management, Resource Group, CredStore, Tenant Resolver | Gears VoteHub needs out of process in Kubernetes have no out-of-process support or remote SDK binding | gears-rust#6259, #6283, #6284, #6370, #5766 |
| [PG-12](#pg-12) | Medium | OIDC AuthN plugin | Plain-HTTP issuers are refused outside the `test-util` feature; the desktop Keycloak and the CI mock IdP are HTTP | gears-rust#6878 (filed 2026-12-21) |
| [PG-13](#pg-13) | Medium | OIDC AuthN plugin | Token must carry a `tenant_id` claim, not bound to the issuer | gears-rust#6439, #6376, #4150 |
| [PG-14](#pg-14) | Medium | Account Management | The root tenant cannot be bootstrapped without an IdP plugin, even with `idp_provisioning: false`; the server reports ready anyway | gears-rust#6879 (filed 2026-12-21) |
| [PG-15](#pg-15) | Medium | ToolKit runtime | Every linked gear starts; configuration cannot leave a linked gear out, so one binary cannot serve profiles with different gear sets | gears-rust#6880 (filed 2026-12-21) (related: gears-rust#6285, #6301, #6192) |
| [PG-16](#pg-16) | — | Quota Resolver, API Gateway | Withdrawn: the required gateway rate-limit zone is documented in Quota Resolver's README | — |
| [PG-17](#pg-17) | Medium | AuthN Resolver / API Gateway, `SecurityContext` | No convention for the context tenant ("acting in a faculty") from the client to the PEP | gears-rust#6881 (filed 2026-12-21) |
| [PG-18](#pg-18) | Medium | Event Broker | `only_mine` matches the caller's own tenant only; personal events of a sub-tenant election miss their recipient | gears-rust#6882 (filed 2026-12-21) (related: #5993) |
| [PG-19](#pg-19) | Medium | Quota Enforcement | A cap below the amount in use is refused (`CAP_BELOW_CONSUMED`), so a plan downgrade is blocked | gears-rust#6883 (filed 2026-12-21) |
| [PG-20](#pg-20) | Medium | Tenant Resolver, Account Management | The AM-backed tenant-resolver plugin lives inside the AM crate | gears-rust#6532 |
| [PG-21](#pg-21) | Low | Event Broker | `process.cluster` is validated but ignored when the gear is embedded; the broker needs a cluster gear serving its profile, which is undocumented | gears-rust#6884 (filed 2026-12-21) (related: gears-rust#6371, #6372) |
| [PG-22](#pg-22) | Low | Event Broker | Every storage backend (Kafka with native `librdkafka`, MySQL, Postgres, SQLite, memory) is always compiled in | gears-rust#6885 (filed 2026-12-21) (related: #6248) |
| [PG-23](#pg-23) | Low | OIDC AuthN plugin | `s2s_oauth` is mandatory even when no service-to-service token is used | gears-rust#6886 (filed 2026-12-21) |
| [PG-24](#pg-24) | — | OAGW, License Enforcement | Withdrawn: fixed on `main` for License Enforcement; OAGW's start-up error names the missing feature | — |
| [PG-25](#pg-25) | Low | Event Broker SDK, Types Registry | Event types cannot have a minor version above 0 | gears-rust#5987 |
| [PG-26](#pg-26) | Low | ToolKit (`test-containers`) | Postgres test-container helper not published | gears-rust#6887 (filed 2026-12-21) |
| [PG-27](#pg-27) | Low | cargo-gears (`ls gears`) | The gear catalog of `cargo gears ls gears` lacks most 1.0 gears | constructorfabric/cargo-gears#132 (filed 2026-12-21) |
| [PG-28](#pg-28) | Low | ToolKit (REST routing), toolkit-contract | Custom methods `POST …/{id}:verb` cannot be declared in a REST projection: the router rejects a parameter and literal text in one segment | gears-rust#4463 |

Items without an earlier issue were filed on 2026-12-21 and linked as sub-issues of
constructorfabric/gears-rust#6713; the summary there is
[this comment](https://github.com/constructorfabric/gears-rust/issues/6713#issuecomment-7924164197).
"No milestone" means the issue exists but is not in milestone 18.

## Estimates

Added 2026-12-22 from reading gears-rust `main` (`d0ecb8a6a`), the issues, the open pull
requests and VoteHub's code. Nothing was prototyped. The upstream sizes of PG-04, PG-11,
PG-13, PG-19 and PG-25 are the least certain: design decisions are still open there.

* **Size**: S = a few files; M = one component; L = several components or a data
  migration; XL = a new gear or a programme of work.
* **Risk** of the change: the chance of breaking other users, security or stored data.
* **Upstream %**: confidence that the fix belongs in gears-rust (cargo-gears for PG-27)
  rather than in VoteHub.
* **Built** = the VoteHub workaround exists in this repository.

| ID | In gears-rust: size / risk | In VoteHub only: size / risk | Upstream % | Recommendation |
|----|----------------------------|------------------------------|-----------:|----------------|
| [PG-01](#pg-01) | S / Low | M / High: a second process, or bypass OAGW | 98 | Upstream now; a schema rename |
| [PG-02](#pg-02) | XL / High | M / Medium, built (`vh-access`) | 95 | Keep the interim PDP until RBAC ships |
| [PG-03](#pg-03) | L / Medium–High | L / Medium, built (`vh-onboarding`) | 65 | Split: IdP contract upstream (85), sign-up flow local (45) |
| [PG-04](#pg-04) | L / High | S / Low, built | 90 | Upstream; VoteHub need not wait |
| [PG-05](#pg-05) | S / Medium | S / Low, built (`vh-access`) | 90 | Upstream; a security default |
| [PG-06](#pg-06) | L / High | S / Medium, built (expands tenant ids) | 95 | Upstream; do not replicate the closure locally |
| [PG-07](#pg-07) | L / Medium | M / Medium, not built (relay) | 75 | Polling serves limited managers; build the relay if the load test needs it; `410` and the SSE opt-in upstream |
| [PG-08](#pg-08) | M / Medium | S / Medium, not built | 90 | Local now |
| [PG-09](#pg-09) | M / High (stored-secret migration) | M / High: a throwaway plugin | 97 | Upstream only |
| [PG-10](#pg-10) | S–M / Low | S / Low: use the published artifacts | 97 | Largely resolved |
| [PG-11](#pg-11) | XL / High | L / High: own remote clients | 98 | Upstream only; keep these gears in process until then |
| [PG-12](#pg-12) | S / Medium | S / Low, built (TLS in compose) | 80 | Upstream, loopback and private hosts only |
| [PG-13](#pg-13) | M / High | S / Low, built (realm mapper) | 85 | Issuer binding upstream; the mapper stays local |
| [PG-14](#pg-14) | S–M / Medium | S / Low, built | 95 | Upstream; readiness is wrong |
| [PG-15](#pg-15) | M / Medium–High | S / Low: one build per environment (`make gears-build`) | 65 | Either; the local way gives up the single binary |
| [PG-17](#pg-17) | M / Medium–High | S / Low, built (tenant in the request) | 60 | Ask for a documented convention first |
| [PG-18](#pg-18) | M / High | S / Low, planned | 35 | Local; ask upstream for documentation only |
| [PG-19](#pg-19) | M / Medium–High | M / Medium, planned | 60 | Local; upstream as an opt-in |
| [PG-20](#pg-20) | M / Medium | L / High: would read AM's database | 95 | Upstream only |
| [PG-21](#pg-21) | S / Low | S / Low, built | 95 | Upstream |
| [PG-22](#pg-22) | S / Low–Medium | not possible without a fork | 90 | Upstream |
| [PG-23](#pg-23) | S / Low | S / Low, built | 95 | Upstream |
| [PG-25](#pg-25) | S–M / High | S / Low: use a new major version | 97 | Upstream; re-test on GTS 0.17.2 first |
| [PG-26](#pg-26) | S / Low | S / Low: plain `testcontainers` | 40 | Local |
| [PG-27](#pg-27) | S / Low | nothing needed | 97 | Upstream (cargo-gears) |
| [PG-28](#pg-28) | L / High (axum major version) | S / Low, built | 90 | Local until axum releases the fix |

The [findings of phases 6 and 8](#found-while-wiring-phases-6-and-8), all worked around in VoteHub:

| Finding | In gears-rust: size / risk | Upstream % |
|---------|----------------------------|-----------:|
| AM's undocumented PDP constraints | S / Low (document) | 90 |
| Keycloak client scope `kc-admin-api` | S / Low (document) | 97 |
| Group members limited to the group's tenant | M / High | 35 (looks like deliberate isolation) |
| Resource Group answers 500 to memberships added at the same time | not investigated | not estimated |
| A consumer whose first JOIN is refused ends silently | not investigated | not estimated |
| SQLite in memory loses its only connection | S–M / Medium (cause not investigated) | 75 |

---

## Critical

### PG-01

**OAGW and License Enforcement cannot run in one process** · Critical · Evidence: run, source

* **What is missing.** `cf-gears-oagw` 0.10.2 (`api/rest/dto.rs`, enum `Window`: second,
  minute, hour, day) and `cf-gears-license-enforcement-sdk` 0.3.4 (`models.rs`, struct
  `Window`: validity window) both derive `utoipa::ToSchema` under the name `Window`.
  When both gears are linked, `toolkit::api::openapi_registry` panics at start:
  "OpenAPI schema name collision: `Window` is registered with two different definitions".
  Still the case on `main`. The same class of bug was fixed once for one pair of gears
  (gears-rust#6134, model-registry / bss-ledger); nothing prevents the next one.
* **Why VoteHub needs it.** The desktop shape is one process (ADR-0015, VH-DEP-001).
  VoteHub needs License Enforcement (tiers, secret ballots: ADR-0007) and OAGW (webhook
  delivery: ADR-0014) together; running OAGW out of process is not possible either
  (PG-11).
* **Component to change.** OAGW (rename or alias the schema, e.g.
  `#[schema(as = OagwRateLimitWindow)]`) and License Enforcement SDK (same); ToolKit
  OpenAPI registry: prefix component names per gear, or a CI check that starts every 1.0
  gear in one process (the reference bundle of gears-rust#6301 / #6309 would catch it).
* **VoteHub workaround.** OAGW is pinned but not linked. Notification Manager sends webhooks itself
  behind a port (DESIGN §8.4), with its own signature, limit per organization and address
  checks, until this is fixed.
* **Upstream.** gears-rust#6876, filed 2026-12-21 as a sub-issue of constructorfabric/gears-rust#6713.

### PG-02

**No role-based PDP (RBAC)** · Critical · Evidence: source, design

* **What is missing.** The published AuthZ plugins are `static-authz-plugin` and
  `tr-authz-plugin`; the latter is tenant isolation only (gears-rust#6279). There is no
  policy store with roles, role assignments to users and groups, or inheritance to
  sub-tenants. The `policy-engine` gear on `main` is admission control, not RBAC.
* **Why VoteHub needs it.** VoteHub's access model is role-based: tenant admin, election
  manager (scoped to election collections), observer, auditor, voter, product admin and
  product support (PRD §6, DESIGN §6.3, [authorization.md](arch/authorization.md)).
  The Vote Admin panel assigns roles to users and groups (PLAN phase 6.2).
* **Component to change.** RBAC (Access Policy Manager) and its AuthZ Resolver plugin;
  built-in roles from configuration (gears-rust#6337), permission boundaries
  (gears-rust#6338), management API that respects tenant barriers (gears-rust#6374), PDP
  answers no wider than the grant (gears-rust#6373), permission catalogs per gear
  (gears-rust#6278).
* **VoteHub workaround.** Interim PDP (ADR-0004): the Access gear, an AuthZ plugin with a
  role matrix and stored assignments to users and groups.
* **Upstream.** gears-rust#4320, #6334, #6337, #6338, #6373, #6374, #6278 (all in
  milestone 18). The RBAC gear and its PDP are in the open pull request
  constructorfabric/gears-rust#4736 (about 78,000 added lines): on 2026-12-22 it had
  merge conflicts and requested changes, one of them a security finding.

## High

### PG-03

**No self-service sign-up in Account Management** · High · Evidence: source, design

* **What is missing.** The AM IdP plugin contract (`cf-gears-account-management-sdk`
  0.10.3, `idp.rs`, `idp_user.rs`) has `provision_tenant`, `provision_user` (username,
  email, names, optional password), `update_user`, `list_users`, `deprovision_*` and
  service-account operations. It cannot:
  * create a user whose email is already verified and who has no password yet (the user
    sets it through Keycloak's own flow);
  * link a brokered identity (GitHub / Google) to a new AM user and tenant, or to an
    invited user, and find a user by such an identity;
  * send the IdP's invitation / set-password ("execute actions") email for an invited
    user.

  AM itself is invite-only: there is no public sign-up flow that creates a top-level
  tenant and its first administrator.
* **Why VoteHub needs it.** The VoteHub PRD requires self-registration with email
  confirmation, social login, forgot password and invitations (ADR-0018,
  [users-and-groups.md](arch/users-and-groups.md)). The scenario on
  constructorfabric/gears-rust#6713 asks only for registered accounts, which AM can
  provision; hence High, not Critical.
* **Component to change.** Account Management (a sign-up saga: new top-level tenant +
  first admin), the IdP plugin contract (`IdpNewUser`: `email_verified`, required
  actions, federated identity link; an `invite_user` / `send_required_actions` call),
  Keycloak IdP plugin (implementation).
* **VoteHub workaround.** `vh-onboarding` implements `SelfSignupIdpV1` and talks to
  Keycloak directly (ADR-0018): a second Keycloak integration next to AM's.
* **Upstream.** gears-rust#6877, filed 2026-12-21 as a sub-issue of constructorfabric/gears-rust#6713.

### PG-04

**AM-owned user groups** · High · Evidence: source, design

* **What is missing.** User groups owned by Account Management, stored in Resource
  Group, usable as RBAC subjects.
* **Why VoteHub needs it.** Elections are sent to groups and the eligibility snapshot
  is taken from group membership (PRD, DESIGN §6.6); roles are granted to groups.
* **Component to change.** Account Management, Resource Group, RBAC.
* **VoteHub workaround.** User groups are Resource Group groups of the user-group type
  that the AM SDK already publishes (`USER_GROUP_RG_TYPE_CODE`); `vh-access` resolves
  roles granted to them.
* **Upstream.** gears-rust#6331, #6375 (milestone 18).

### PG-05

**Barrier crossing is granted to any caller** · High · Evidence: source (issue)

* **What is missing.** With the TR AuthZ plugin a PEP that asks for
  `barrier_mode: ignore` gets it for every caller, so the PDP cannot restrict crossing
  self-managed tenant barriers to specific roles.
* **Why VoteHub needs it.** Universities are self-managed tenants behind barriers; only
  product admin and product support in the root tenant may cross them, and only for
  admin resources (ADR-0003, DESIGN §17 #11). Without this the interim PDP is the only
  guard.
* **Component to change.** TR AuthZ plugin; RBAC PDP (PG-02).
* **Upstream.** gears-rust#5830 (milestone 18).

### PG-06

**No tenant closure for PEP gears outside Account Management** · High · Evidence: source (issue)

* **What is missing.** `in_tenant_subtree` constraints from the PDP can only be turned
  into SQL inside AM's database; a gear such as Election Manager has no supported way to
  keep a local `tenant_closure`.
* **Why VoteHub needs it.** A university tenant admin sees and manages elections of
  its faculties (sub-tenants), and lists must be filtered in the database (OData lists,
  secure ORM) rather than per row.
* **Component to change.** AuthZ Resolver SDK / ToolKit DB (secure ORM), Account
  Management (closure replication, e.g. through Event Broker).
* **VoteHub workaround.** Expand the subtree through Tenant Resolver per request and
  filter with `IN (...)`: works for the demo's sizes, not in general.
* **Upstream.** gears-rust#5563 (milestone 18).

### PG-07

**Event Broker consumption from browsers** · High · Evidence: source, design

* **What is missing.** JOIN filters (by subject, by event type) and the documented JOIN
  checks and limits are not built (gears-rust#5978); a terminated subscription answers
  `404`, not `410` (gears-rust#5977); there is no way to listen over REST without
  creating a consumer group (gears-rust#6627, no milestone); `GET /v1/events:sse` is
  registered unconditionally instead of the documented deployment opt-in
  (gears-rust#5984, no milestone).
* **Why VoteHub needs it.** Live dashboards are fed from Event Broker over SSE
  (ADR-0016, VH-LIVE-*). Without JOIN filters, `public_tally_updated` reaches every voter
  of the tenant and turnout would reach managers of other collections; filtering only in the
  browser is not an access control. Hundreds of open tabs each need a subscription.
* **Component to change.** Event Broker (consume contract, delivery).
* **Platform 1.0 scope.** 1.0 only rejects a non-empty JOIN `filter` with `400`; the
  filter engine moved to gears-rust#6237, which has no milestone.
* **Also seen (run).** Open `events:sse` streams hold up the shutdown of the server.
* **VoteHub workaround.** The SPA subscribes per event type and tenant and filters by
  election. Managers limited to collections are refused these events and poll `live-state`.
  The Results Engine's own SSE relay (ADR-0016 fallback) is not built.
* **Upstream.** gears-rust#5978, #5977 (milestone 18); #5984, #6627, #6237 (no milestone).

### PG-08

**Named consumer groups** · High · Evidence: source

* **What is missing.** `cf-gears-event-broker` 0.7.3 answers `501` for a named consumer
  group (`api/rest/handlers/delivery/subscriptions.rs`); only anonymous groups work.
* **Why VoteHub needs it.** Results Engine, Election Manager and Notification Manager
  consume with exactly-once effects and must resume after restart and scale out with a
  stable group id (DESIGN §11.2, recovery demo of PLAN phase 8).
* **Component to change.** Event Broker (Types Registry provisioning of groups, JOIN).
* **VoteHub workaround.** Each gear creates an anonymous group once and stores its id;
  the Results Engine does. Only the principal that created an anonymous group may join or delete
  it, so each consumer needs a service identity that survives restarts. A subscription
  keeps the tenants it was authorized for up to a minute, so events of tenants created
  meanwhile never arrive; a periodic comparison with the source gears makes up for it.
* **Upstream.** gears-rust#5702; explicitly left out of Platform 1.0 (its update of
  2026-12-03).

### PG-09

**Vault / OpenBao CredStore plugin not published** · High · Evidence: source

* **What is missing.** Only `static-credstore-plugin` is on crates.io; the Vault plugin
  exists only as `gears/credstore/v2/plugins/vault-credstore-plugin` (`publish = false`).
* **Why VoteHub needs it.** Webhook credentials are per tenant and rotated without a
  restart (ADR-0014); the Keycloak IdP plugin stores created-realm admin secrets in
  CredStore. A static, configuration-file backend cannot do either.
* **Component to change.** CredStore (publish the v2 packages and the Vault plugin).
* **VoteHub workaround.** Static CredStore plugin on the desktop. It keeps written secrets in memory,
  so webhook secrets are lost when the server restarts and have to be rotated.
* **Upstream.** gears-rust#4285, #6268 (milestone 18).

### PG-10

**Images and Helm charts for Flight Control and Event Broker** · High, largely resolved · Evidence: source, registry

* **What is missing.** The umbrella chart (gears-rust#6308) and Cluster's image and
  chart: `main` has recipes for them, but the public registry denies reading them (not
  published yet, or private).
* **Resolved.** The images `flight-control` and `event-broker` (0.5.2) and their charts
  are public under `ghcr.io/constructorfabric` (checked 2026-12-22 by listing tags; not
  pulled or run). The crates stay `publish = false`, which does not matter for images.
* **Why VoteHub needs it.** The cloud shape runs on Kubernetes with Helm, Flight
  Control hosting the edge gears and Event Broker replicas with failover (ADR-0015, PLAN
  phase 8).
* **Component to change.** Flight Control, Event Broker, release packaging.
* **Upstream.** gears-rust#6307, #6308, #6227 (Flight Control 1.0 epic), #5717, #6369
  (milestone 18).

### PG-11

**Out-of-process support of the gears VoteHub needs** · High · Evidence: source (issues)

* **What is missing.** OAGW has no out-of-process mode (gears-rust#6259); Account
  Management has no remote SDK binding (gears-rust#6283); Resource Group's REST contract
  is on `main` since 2026-12-13, its issue is still open (gears-rust#6284);
  CredStore has no contract, REST projection or binary (gears-rust#6370); Tenant
  Resolver OoP is open (gears-rust#5766); out-of-process workers have no production AuthN
  (gears-rust#6273, #6287).
* **Checked again for the Helm chart** (2026-12-22, source of the published crates): of the
  SDKs VoteHub calls, Account Management, Resource Group, CredStore and Tenant Resolver have
  no `rest` or `grpc` client. The calls VoteHub's workers make as a service identity would
  fail as well: remote clients forward the caller's bearer token, and an identity built
  inside the process has none. Product Admin's `AdminResourcesV1` works in process only.
  VoteHub's chart therefore runs all gears as one pod.
* **Why VoteHub needs it.** The Kubernetes shape runs VoteHub gears out of process and
  calls these platform gears remotely (ADR-0015); PG-01 also needs OAGW out of process as
  a way around.
* **Component to change.** OAGW, Account Management SDK, Resource Group SDK,
  CredStore, Tenant Resolver, AuthN for workers.
* **Upstream.** gears-rust#6226 (epic), #6259, #6283, #6284, #6370, #5766, #6273, #6287
  (milestone 18). Draft pull requests: constructorfabric/gears-rust#6506 (Account
  Management REST contract) and #6624 (Tenant Resolver out of process).

## Medium

### PG-12

**OIDC AuthN plugin refuses plain-HTTP issuers** · Medium · Evidence: run, source

* **What is missing.** `cf-gears-oidc-authn-plugin` 0.6.3 validates every IdP URL with
  `UrlSecurityPolicy::STRICT`; plain HTTP is allowed only by
  `allow_insecure_http_for_tests()`, behind the `test-util` Cargo feature. Startup fails
  with "`s2s_oauth.discovery_url` must use https".
* **Why VoteHub needs it.** The desktop launcher runs Keycloak on
  `http://localhost:8076`, and CI uses a mock OIDC provider; both are local and offline
  (VH-DEP-001). Building production gears with a test feature is not acceptable.
* **Component to change.** OIDC AuthN plugin: an explicit, logged configuration opt-in
  for HTTP limited to loopback / private hosts (as OAGW's `allow_http_upstream` does).
* **VoteHub workaround** (phase 6). Keycloak also listens on TLS inside the compose network,
  with a launcher-generated CA passed through `http_client.custom_ca_certificate_paths`,
  and `discovery_url` points there. Browsers keep `http://localhost:8076`, which is then
  the `iss` of the tokens; the plugin refuses it as `issuer` and accepts it as
  `issuer_pattern`.
* **Upstream.** gears-rust#6878, filed 2026-12-21 as a sub-issue of constructorfabric/gears-rust#6713.

### PG-13

**Tenant claim in tokens** · Medium · Evidence: source

* **What is missing.** The plugin rejects tokens without the claim mapped to
  `subject_tenant_id` (`tenant_id` by default), and the claim is not bound to the
  issuer (gears-rust#6439). Keycloak emits it only with a protocol mapper from the
  `tenant_id` user attribute that the Keycloak IdP plugin writes. External IdPs without
  CF-native claims are an open question (gears-rust#4150, #6376).
* **Why VoteHub needs it.** Every request needs the user's home tenant; social
  sign-in users are created by `vh-onboarding` (PG-03), which must also set the
  attribute.
* **Component to change.** OIDC AuthN plugin; Keycloak IdP plugin (document or create the
  mapper).
* **VoteHub workaround.** The realm import of the launcher defines the mapper.
* **Upstream.** gears-rust#6439, #6376, #4150 (milestone 18).

### PG-14

**Account Management needs an IdP plugin to bootstrap the root tenant** · Medium · Evidence: run

* **What is missing.** With `root_tenant_type.idp_provisioning: false` and no IdP plugin
  linked, AM's bootstrap saga still calls the IdP and fails ("provision_tenant not
  implemented" from the no-op provider); with `bootstrap.strict: false` AM then runs
  without a root tenant. With `bootstrap.strict: true` the failure is only a logged
  lifecycle-task error: `/readyz` still answers `200` with no root tenant (re-checked
  with the IdP plugin unreachable).
* **Why VoteHub needs it.** `dev` and `e2e` run without Keycloak; the root tenant (the
  product's own tenant) must exist in AM.
* **Component to change.** Account Management (skip the IdP step when provisioning is
  off; in strict mode fail start-up or readiness).
* **VoteHub workaround.** Link `cf-gears-static-idp-plugin` (echo mode) with
  `bootstrap.strict: true`; the Keycloak IdP plugin is linked but `enabled: false` until
  phase 6.
* **Upstream.** gears-rust#6879, filed 2026-12-21 as a sub-issue of constructorfabric/gears-rust#6713.

### PG-15

**Configuration cannot leave a linked gear out** · Medium · Evidence: run, source

* **What is missing.** `GearRegistry::discover_and_build` starts every gear linked into
  the binary (`inventory`); a gear absent from the configuration gets its default
  configuration, which usually fails. Only some plugins (Keycloak IdP) have an `enabled`
  flag of their own.
* **Why VoteHub needs it.** One `votehub-server` binary serves `dev`, `e2e`, desktop and
  Kubernetes profiles with different gear sets (static vs. Keycloak IdP, static vs. OIDC
  AuthN, OAGW in or out of process). Today every profile must configure every linked
  gear, and alternatives are kept apart only by plugin priorities.
* **Component to change.** ToolKit runtime: an `enabled: false` (or "only configured
  gears") switch per gear, checked before `init`.
* **Upstream.** gears-rust#6880, filed 2026-12-21 as a sub-issue of constructorfabric/gears-rust#6713. Related, not the same: gears-rust#6285 (explicit gear composition),
  #6301 (processes and plugins per profile), #6192 / #6193 (plugin selection).

### PG-16

**Withdrawn.** Quota Resolver's `POST /quota-resolver/v1/quota-state` names the API
Gateway rate-limit zone `rl_quota_resolver_quota_state`, and the gateway refuses to start
until the host defines it. Quota Resolver's README (published with 0.1.1) says so; it is
host configuration by design. VoteHub defines the zone in `config/*.yaml`.

### PG-17

**Context tenant convention** · Medium · Evidence: design

* **What is missing.** `SecurityContext` has the subject's home tenant but no context
  tenant, and there is no platform convention (header or path parameter) for "act in
  this sub-tenant" from the client to the PEP's `context_tenant_id`.
* **Why VoteHub needs it.** The organization switcher lets a university admin act in a
  faculty (DESIGN §17 #10); every VoteHub gear would otherwise invent its own.
* **Component to change.** AuthN Resolver / API Gateway (carry and validate it),
  `SecurityContext`, AuthZ Resolver SDK (PEP helper).
* **Upstream.** gears-rust#6881, filed 2026-12-21 as a sub-issue of constructorfabric/gears-rust#6713.

### PG-18

**`only_mine` and personal events in sub-tenants** · Medium · Evidence: design, source

* **What is missing.** `only_mine` matches events whose `subject_tenant` is the caller's
  own tenant, so a personal event about a faculty election does not reach a voter whose
  home tenant is the university.
* **Why VoteHub needs it.** `invited` and `released_to_voter` notifications (DESIGN §11,
  §17 #12).
* **Component to change.** Event Broker (match the recipient, not the tenant), or a
  documented convention that personal events use the recipient's tenant.
* **VoteHub workaround.** Do not use `only_mine`: subscribe to the whole subtree, and let the PDP
  limit personal event types to `owner_id` = the caller.
* **Upstream.** gears-rust#6882, filed 2026-12-21 as a sub-issue of constructorfabric/gears-rust#6713 (related: gears-rust#5993).

### PG-19

**Quota caps below the amount in use are refused** · Medium · Evidence: source

* **What is missing.** Quota Enforcement 0.6.3 refuses a cap below current consumption
  (`CAP_BELOW_CONSUMED`; also in `main`'s DESIGN).
* **Why VoteHub needs it.** "Downgrades are never blocked" (VH-LIC-008): an account with
  two active elections may move to the free tier and simply cannot open a new one.
* **By design today.** Quota Enforcement's PRD requires the refusal and its DESIGN keeps
  it as invariant I6, so this is a request to change a requirement, not a bug.
* **Component to change.** Quota Enforcement: a cap that only blocks new debits, as an
  opt-in.
* **VoteHub workaround.** Cap = max(new limit, in use), lowered as units return
  ([licensing.md](arch/licensing.md)).
* **Upstream.** gears-rust#6883, filed 2026-12-21 as a sub-issue of constructorfabric/gears-rust#6713.

### PG-20

**AM-backed tenant-resolver plugin inside the AM crate** · Medium · Evidence: source

* **What is missing.** The plugin is `account_management::tr_plugin`, enabled by
  `tr_plugin.enabled`; it works only where AM runs in the same process.
* **Why VoteHub needs it.** Fine for the desktop; the Kubernetes shape resolves tenants
  in other processes.
* **Component to change.** Tenant Resolver / Account Management.
* **Upstream.** gears-rust#6532 (milestone 18).

## Low

### PG-21

**Event Broker's `process.cluster` is ignored when the gear is embedded** · Low · Evidence: run, source

* **What is missing.** `cf-gears-event-broker` 0.7.3 validates `process.cluster`
  (`config/checks.rs`) but only the unpublished `event-broker-server` binary acts on it.
  Embedded in an application, `mode: memory` is silently ignored: the gear resolves its
  `event-broker` cluster profile from the cluster gear, finds none, and logs "resolving
  the event-broker cluster profile failed" as a background lifecycle error; `/readyz`
  answers `503`. What works: link the cluster gear, add an `event-broker` profile to its
  configuration, and set `mode: remote`. Neither crate documents this.
* **Why VoteHub needs it.** The desktop server embeds Event Broker and Cluster together.
* **Component to change.** Event Broker (reject or honour `process.cluster` when
  embedded; document the embedded layout), Cluster (document shared profiles).
* **VoteHub workaround.** The working layout in `config/*.yaml`.
* **Upstream.** gears-rust#6884, filed 2026-12-21 as a sub-issue of constructorfabric/gears-rust#6713 (related: gears-rust#6371, #6372, milestone 18).

### PG-22

**Event Broker always compiles every backend** · Low · Evidence: source

* **What is missing.** `cf-gears-event-broker` depends unconditionally on the Kafka
  (`rdkafka`, native `librdkafka` build), MySQL, Postgres, SQLite and memory backends.
* **Why VoteHub needs it.** VoteHub uses SQLite and Postgres only; Kafka adds a native
  build and its toolchain to every VoteHub build and image.
* **Component to change.** Event Broker: one Cargo feature per backend.
* **Upstream.** gears-rust#6885, filed 2026-12-21 as a sub-issue of constructorfabric/gears-rust#6713 (related: gears-rust#6248).

### PG-23

**`s2s_oauth` is mandatory in the OIDC AuthN plugin** · Low · Evidence: run

* **What is missing.** The configuration fails without `s2s_oauth`, although VoteHub
  makes no service-to-service token exchange through this plugin.
* **Component to change.** OIDC AuthN plugin (make the section optional).
* **Upstream.** gears-rust#6886, filed 2026-12-21 as a sub-issue of constructorfabric/gears-rust#6713.

### PG-24

**Withdrawn.** License Enforcement 0.3.3 needs its admission plugin crate linked by
the application; on `main` it depends on `cf-gears-le-issue-admission-plugin` itself
(not yet released). OAGW on a database needs its `cluster` Cargo feature, and its
start-up error says exactly that. Neither needs an issue.

### PG-25

**Event types cannot have a minor version above 0** · Low · Evidence: source (issue)

* **What is missing.** The self-referencing event base type turns every minor bump into
  a narrowing.
* **Why VoteHub needs it.** VoteHub's event types start at `v1`; evolving them without a
  major version needs this.
* **Component to change.** Event Broker SDK / Types Registry.
* **Upstream.** gears-rust#5987 (milestone 18).

### PG-26

**`test-containers` not published** · Low · Evidence: source

* **What is missing.** gears-rust's `libs/test-containers` is `publish = false`.
* **Why VoteHub needs it.** VoteHub's DB-behaviour tests (DESIGN §15) need a Postgres
  container helper; git dependencies are not allowed in commits (AGENTS.md).
* **Component to change.** ToolKit (publish the crate).
* **VoteHub workaround.** The plain `testcontainers` crate.
* **Upstream.** gears-rust#6887, filed 2026-12-21 as a sub-issue of constructorfabric/gears-rust#6713.

### PG-27

**`cargo gears ls gears` lacks most 1.0 gears** · Low · Evidence: run

* **What is missing.** cargo-gears 0.0.10 lists a fixed catalog of 15 system gears;
  Account Management, Event Broker, Resource Group, Cluster, CredStore plugins, License
  and Quota gears, OIDC AuthN and the IdP plugins are not in it.
  `cargo gears manifest validate` accepts all 29 VoteHub entries.
* **Component to change.** cargo-gears (generate the catalog from crates.io or the
  gears-rust workspace).
* **Upstream.** constructorfabric/cargo-gears#132, filed 2026-12-21 as a sub-issue of constructorfabric/gears-rust#6713.

### PG-28

**Custom methods cannot be declared in a REST projection** · Low · Evidence: run

* **What is missing.** `#[toolkit::rest_contract]` accepts `#[post("/elections/{id}:open")]`,
  but the axum router linked by ToolKit 0.16 (matchit before 0.9.2) panics at start-up:
  "Only one parameter is allowed per path segment".
* **Why VoteHub needs it.** DESIGN §12 uses Google-style custom methods for lifecycle
  actions (`:schedule`, `:open`, `:close`, `:release`, `:unschedule`) and `:test` on
  webhooks.
* **Component to change.** ToolKit (matchit upgrade), then toolkit-contract.
* **VoteHub workaround.** The methods are `#[server_manual]`; the gear registers a bare
  `POST …/{id}` route and splits the suffix, as Event Broker does for `:seek`
  (docs/arch/gears.md §2). The generated client is unaffected.
* **Upstream.** gears-rust#4463 (Event Broker's `action_suffix.rs` tracks it).

---

## Re-validation

Every item was checked again on 2026-12-21: findings seen at start-up were reproduced,
source findings were re-read in the published crate and on gears-rust `main`
(`d0ecb8a6a`), and every referenced issue was re-read for state and milestone (all open).
Severity is measured against the scenario posted on constructorfabric/gears-rust#6713
first and the VoteHub PRD second.

| ID | Change | Reason |
|----|--------|--------|
| PG-03 | Critical → High | The #6713 scenario needs registered accounts only; self-registration and social login are VoteHub PRD requirements |
| PG-14 | wording | Reproduced: in strict mode the failed bootstrap does not fail readiness |
| PG-16 | withdrawn | Documented in Quota Resolver's published README |
| PG-21 | Medium → Low, cause corrected | `process.cluster` is read only by the unpublished `event-broker-server`; embedded, it is ignored |
| PG-24 | withdrawn | Fixed on `main` for License Enforcement; OAGW's error is explicit |
| others | unchanged | Reproduced or re-read; still present on `main` |

Corrected on 2026-12-22, against gears-rust `main` at the same commit, the issues and the
public registry:

| ID | Change | Reason |
|----|--------|--------|
| PG-04 | workaround corrected | VoteHub uses the AM SDK's user-group type, not one of its own |
| PG-07, PG-08 | Platform 1.0 scope added | The issues' updates of 2026-12-03 leave the filter engine and named groups out of 1.0 |
| PG-10 | largely resolved, severity unchanged | Images and charts of both are public; the umbrella chart and Cluster are open |
| PG-11 | Resource Group narrowed | Its REST contract is on `main` |

## Found while wiring phases 6 and 8

Worked around in VoteHub and not filed upstream yet. Evidence: run.

| Component | Finding | Workaround |
|-----------|---------|------------|
| Account Management | its PEPs accept PDP constraints on `id` for some resource types and on `owner_tenant_id` for others, undocumented; the wrong one denies | `vh-access` returns both as alternatives |
| Keycloak IdP plugin | the service accounts need a client scope `kc-admin-api`, which only its source mentions | declared in the realm file |
| Resource Group | a member must belong to the group's own tenant, so a university group cannot contain faculty users | the demo data keeps groups in the members' tenant |
| Resource Group | `list_memberships` is paged by `group_id` alone, which is not unique: a page that ends inside a group loses the rest of that group, without an error | callers order by `resource_id`; later pages take the order from the cursor |
| Keycloak IdP plugin | `admin_user_id` sets the user's `tenant_id` but not the membership of the tenant's group that `list_users` reads, and deleting the tenant leaves the attribute behind | `vh-onboarding` adds the membership, and removes the attribute when a sign-up fails |
| Resource Group | of memberships added at the same time some are answered with 500 (11 of 400, 21 of 1,000 on PostgreSQL); the same request succeeds when it is sent again | `testing/e2e/load.py` sends it again; the screens add one at a time |
| Event Broker SDK | a consumer whose first JOIN is refused, for example because the broker has not provisioned the topics yet, ends without an error or a runtime event (`run_slot` returns it to a task nobody reads) | `vh-gear-support` waits for `SubscriptionStarted` for five seconds and starts it again |
| ToolKit DB, SQLite in memory | a request abandoned by the browser can close the only connection, and with it the database | browser tests use SQLite files (`testing/e2e/web_server.py`) |

## Not gaps (checked)

* **Version skew.** All 76 `cf-*` crates in `Cargo.lock` resolve to one version each;
  no ToolKit duplicates.
* **Shared database.** In the `docker` profile all gears use one Postgres database.
  ToolKit keeps a migration journal per gear; the gears that use the ToolKit outbox
  (Event Broker, Quota Enforcement storage, Types Registry) set their own table prefix;
  the table names read in the migrations of the linked gears do not collide. Not yet run
  against Postgres in phase 4 (no Docker on the machine that did the wiring);
  gears-rust#4599 tracks namespacing of gear-owned objects.
* **License Enforcement as License Resolver backend.** License Enforcement is itself a
  License Resolver plugin (priority 50 beats the static plugin's 100), so tier grants can
  be issued at runtime; whether its grant model expresses the three tiers is still
  DESIGN §17 #2.
* **Keycloak realm layout.** The Keycloak IdP plugin supports a shared realm, which
  matches the decision of DESIGN §17 #3.
