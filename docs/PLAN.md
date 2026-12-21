# VoteHub — Project Plan

VoteHub is the demo application for
[gears-rust#6713 — Demo application for Platform v1.0](https://github.com/constructorfabric/gears-rust/issues/6713):
a multi-tenant service where organizations (universities) run elections and polls and
their people vote, built on [Gears Platform 1.0](https://github.com/constructorfabric/gears-rust/issues/5448).
This plan sets the order of work, the deliverables of each phase, and what "done" means
for each. It is a living document: tick a box (`[x]`) when its item is done, and only
then.

## Status

The issue's checklist ([gears-rust#6713](https://github.com/constructorfabric/gears-rust/issues/6713)):

- [ ] **scenario** — specified in PRD §0 and DESIGN §1; done when the scenario e2e passes (phase 8)
- [ ] **backend** — phases 4, 5, 7
- [ ] **frontend — user interface** — phases 6, 8
- [ ] **frontend — admin panel** (Vote Admin + Product admin) — phases 6, 8

Phases (a phase is ticked when every item in its section below is ticked):

- [ ] 0 — Repository bootstrap: workspace, tooling, CI, desktop launcher skeleton
- [ ] 1 — Product requirements: [`docs/PRD.md`](PRD.md) (drafted; body rewrite and review pending)
- [ ] 2 — Design and decisions: [`docs/DESIGN.md`](DESIGN.md), [`docs/ADR/`](ADR/README.md) 0001–0018 (drafted; review pending)
- [ ] 3 — Architecture guides: `docs/arch/*`
- [ ] 4 — Platform gears (crates.io): `docs/arch/gears.md` §1, `Gears.toml`
- [ ] 5 — VoteHub gear contracts: `docs/arch/gears.md` §2, SDK crates, OpenAPI
- [ ] 6 — Mock UI with real sign-in, tenants, users, groups: `apps/web-mock`, Keycloak + AM wiring, `vh-onboarding`, `vh-licensing`
- [ ] 7 — Business gears: Election Manager, Ballot Box, Results Engine, Notification Manager, methods, Product Admin
- [ ] 8 — Integration, demo and hardening: mock → live, scenario e2e, recovery demo, Helm on Kubernetes
- [ ] 9 — Production frontend: `apps/web` (future)

---

## Product in one page

* **Tenant = organization.** Universities are top-level tenants (accounts); faculties
  are managed sub-tenants. Users are managed by Account Management and sign in through
  Keycloak: self-registration with email confirmation, forgot password, GitHub/Google
  social login, and invitations.
* **User groups** live in Resource Group; elections are **sent to groups**.
* **Charts are live**: votes flow Ballot Box → Event Broker → Results Engine → Event
  Broker → browser (SSE); all topics and event types are GTS types in Types Registry.
* **Two deployment shapes**: desktop (one command, offline) and cloud (Kubernetes, Helm).
* **Elections** have questions (single choice, multiple choice, rating), a voting window,
  eligible groups (frozen at opening), a quorum rule, and open or secret ballots.
* **Voters** vote once; turnout is live; after close the totals are reconciled and a
  manager releases the results, which also go to webhooks.
* **Licensing** limits voters per election and active elections and gates secret ballots.
* **Product administrators** in the root tenant manage everything from a Django-admin-like
  panel.

### Four control panels (one SPA, role-gated areas)

| Panel | Issue interface | Route | Who |
|-------|-----------------|-------|-----|
| Survey (voting) panel | User interface | `/vote/:electionId` | eligible voters |
| User panel | User interface | `/me` | everyone signed in |
| Tenant admin panel | Vote Admin interface | `/admin` | tenant admins, election managers, observers, auditors |
| System admin panel | Product admin interface | `/product` | `product_admin`, `product_support` in the root tenant |

### Licensing tiers

| | **Show of Hands** (free) | **Town Hall** | **Referendum** |
|---|---|---|---|
| Voters per election | 25 | 200 | 10,000 |
| Active elections (account) | 1 | 2 | 10 |
| Secret ballots | — | ✓ | ✓ |
| Price | $0 | TBD | TBD |

Plan ids: `show_of_hands`, `town_hall`, `referendum`.

---

## Phase 0 — Repository bootstrap

```
apps/
  votehub-server/        embedded server: platform gears + VoteHub gears in one process
  web-mock/              clickable mock: React + Vite + TypeScript + Tailwind + shadcn/ui
  web/                   production frontend (phase 9)
gears/                   VoteHub gears: elections, ballot-box, results, notifications,
                         methods/{single,multiple,rating}, licensing, product-admin
config/                  dev.yaml, e2e.yaml, docker.yaml, licensing.yaml, rbac-roles.yaml
deploy/
  compose/               desktop launcher: postgres, keycloak (realm import), openbao,
                         mailpit + http receiver, server, web
  helm/                  umbrella chart + one chart per VoteHub gear
docs/                    PRD.md, DESIGN.md, PLAN.md, ADR/, arch/
testing/e2e/             Playwright (API + UI), resilience scripts
tools/seed/              demo data through public APIs (two universities)
Gears.toml, Cargo.toml, Makefile, AGENTS.md, CLAUDE.md
```

Tasks:

- [x] `AGENTS.md`: commit rules (sign-off, message format, no AI-tool attribution) and GTS
      identifier rules (`gts.vh.votehub.*`, platform base types); `CLAUDE.md` points to it
- [x] `.gitignore` (reference checkouts, secrets, build output)
- [x] Commit rules enforced: `tools/git-hooks/commit-msg` (`make hooks`),
      `tools/scripts/check_commit_msg.py`, `.github/workflows/commit-rules.yml`
- [x] GTS validation: `make gts-check` = gears-rust's `gts-validator --strict` +
      `tools/scripts/check_gts_ids.py`; `.github/workflows/gts-validation.yml`
- [x] `AGENTS.md`: gear conventions (toolkit-contract `Api` + REST projection, canonical
      errors, secure ORM, ClientHub, outbox) and crate naming (`vh-*`)
- [x] Cargo workspace (edition 2024, pinned toolchain, strict clippy, `unsafe_code = forbid`)
- [x] `Gears.toml` with `dev`, `e2e`, `docker` environments; `apps/votehub-server` in sync
      (`make gears-sync`)
- [ ] `make demo` brings up the desktop launcher: Postgres, Keycloak realm with demo
      users, OpenBao in dev mode, Mailpit, a small HTTP receiver that displays webhooks
      (`deploy/compose` written; tick when the CI `demo` job is green)
- [x] Makefile targets and CI: `lint`, `test`, `coverage`, `web-check`, `build`, `e2e`, `all`
      (`.github/workflows/ci.yml`; `web-check` is a no-op until `apps/web-mock` exists)

**Done when** `make all` is green on a server with platform gears only, and `make demo`
serves the OpenAPI UI at `/cf/docs` and a Keycloak sign-in page.

## Phase 1 — `docs/PRD.md`

- [x] Draft: vision, personas, elections, question types, audience, voting rules,
      anonymity, results visibility, four panels, identity, licensing tiers, NFRs,
      success metrics, open questions
- [x] §0 alignment with gears-rust#6713 (demo scenario, what the issue changes)
- [x] §0.1 platform-backed requirements: live results (VH-LIVE), groups (VH-GRP),
      sign-up and sign-in (VH-AUTH), deployment shapes (VH-DEP)
- [ ] Rewrite the body to match §0 (elections, RBAC roles, groups, registered voters
      only, release flow, integrations)
- [ ] Resolve open questions (PRD §14) and mark the PRD reviewed

## Phase 2 — `docs/DESIGN.md` and `docs/ADR/`

- [x] DESIGN draft: scenario, platform gears used, VoteHub gears, identity and RBAC,
      self-registration and social login, groups, data model, flows (cast,
      reconcile/release, recovery, webhooks, live dashboards), secret ballots, licensing,
      events with GTS topics, API, frontend, deployment, testing
- [x] ADRs 0001–0018 written (`proposed`) with an index
- [x] All GTS identifiers valid (`make gts-check` passes)
- [ ] DESIGN reviewed
- [ ] ADRs `accepted`
- [ ] Open design questions (DESIGN §17) have owners — especially RBAC timing
      (ADR-0004), License/Quota Enforcement fit (ADR-0007), AM self-service onboarding
      (ADR-0018), Event Broker for browsers (ADR-0016)

## Phase 3 — `docs/arch/` guides

None written yet; each row is one `[ ]` item.

| Done | Guide | Content |
|------|-------|---------|
| [ ] | `multi-tenancy.md` | tenant tree (root → universities → faculties), tenant types and modes, barriers, Tenant Resolver, account = top-level tenant |
| [ ] | `users-and-groups.md` | AM users, self-registration through Onboarding, invitations, groups in Resource Group, sending elections to groups, eligibility snapshot |
| [ ] | `authentication.md` | Keycloak realm (verify email, forgot password, brute force, GitHub/Google brokering, theme), OIDC code + PKCE in the SPA, OIDC AuthN plugin, SecurityContext, acting in a sub-tenant |
| [ ] | `events-and-live-updates.md` | VoteHub topics and event types (GTS ids, schemas, registration in Types Registry), consumer groups, browser subscriptions over SSE, coalescing, fallback relay |
| [ ] | `authorization.md` | RBAC built-in roles, inheritance, collection scope, PEP per endpoint, policy table, interim PDP mode |
| [ ] | `licensing.md` | tiers, `active_elections`, `voters_per_election`, `secret_ballots`, catalog, License/Quota Enforcement projection, plan changes |
| [ ] | `product-administration.md` | root tenant, product roles, admin-resource contract, audit, what is never visible |
| [ ] | `secret-ballots.md` | separation guarantee, flows, residual risk, tests |
| [ ] | `gears.md` | phases 4–5 output |

## Phase 4 — Platform gears (crates.io `cf-gears-*`)

| Done | Gear | Use | When |
|------|------|-----|------|
| [ ] | Flight Control (api-gateway, service-discovery, grpc-hub, types-registry, authn-resolver) | edge, discovery, transport, GTS, AuthN | MVP |
| [ ] | OIDC AuthN plugin | Keycloak JWT validation | MVP |
| [ ] | Account Management + Keycloak IdP plugin, Tenant Resolver | tenants, users, groups | MVP |
| [ ] | AuthZ Resolver + RBAC, Resource Group | roles; user groups that elections are sent to; election collections | MVP (interim PDP until RBAC ships) |
| [ ] | Event Broker | election and ballot events; live dashboard updates to browsers (SSE) | MVP |
| [ ] | Keycloak (container / Helm) | sign-in, email confirmation, forgot password, GitHub/Google brokering | MVP |
| [ ] | CredStore (OpenBao/Vault), OAGW | webhook credentials and outbound calls | MVP |
| [ ] | License Resolver / Enforcement, Quota Resolver / Enforcement | tiers | MVP (fallback per ADR-0007) |
| [ ] | Cluster | leader election, failover in Kubernetes | phase 8 |
| [ ] | ToolKit: `toolkit`, `toolkit_contract`, `toolkit_transport_grpc`, `toolkit_security`, `toolkit_db`, `toolkit_gts`, `toolkit_odata`, `toolkit_canonical_errors`, `toolkit_trace_context` | gear framework | MVP |

- [ ] Pin versions in `Cargo.toml` and `Gears.toml`; `cargo gears ls gears` lists them
- [ ] Record the list and any gaps in `docs/arch/gears.md` (each gap → a gears-rust
      issue linked here)

## Phase 5 — VoteHub gear contracts

| Done | Gear | Crates | Contract highlights |
|------|------|--------|---------------------|
| [ ] | Election Manager | `vh-elections`, `-sdk` | CRUD, schedule/open/close/release, eligibility snapshot, `get_for_voting`, `is_in_snapshot` |
| [ ] | Ballot Box | `vh-ballot-box`, `-sdk` | `cast`, `my_participations`, `counts`, `sealed_ballots` (Results Engine only) |
| [ ] | Results Engine | `vh-results`, `-sdk` | turnout, results, reconciliation status, dashboards, exports |
| [ ] | Notification Manager | `vh-notifications`, `-sdk` | webhooks CRUD/test, deliveries, messages |
| [ ] | Voting methods | `vh-method-single`, `vh-method-multiple`, `vh-method-rating` | `VotingMethodV1` + GTS registration |
| [ ] | Onboarding | `vh-onboarding` | public sign-up (email + password, social completion), `SelfSignupIdpV1` for Keycloak |
| [ ] | Licensing | `vh-licensing`, `-sdk` | catalog, license, plan change |
| [ ] | Product Admin | `vh-product-admin` | admin-resource registry; every gear implements `AdminResourcesV1` |

Per gear: toolkit-contract `Api` + REST projection (stubs answering `501` are enough to
generate OpenAPI for the mock), GTS types, PEP calls listed, migrations planned.

- [ ] Topic and event-type schema files (DESIGN §11.1) registered in Types Registry
- [ ] Election-collection Resource Group type registered in Types Registry
- [ ] Merged OpenAPI generated, so the mock's fake live stream and MSW handlers use the
      real shapes

## Phase 6 — Clickable mock UI with real sign-in, tenants, users and groups

### 6.1 Frontend foundation (`apps/web-mock`)

- [ ] App scaffold: React 19, Vite, TypeScript strict, Tailwind CSS, shadcn/ui, React
      Router, TanStack Query, React Hook Form + Zod, Recharts, `oidc-client-ts`
- [ ] Typed client from OpenAPI; MSW for VoteHub gears not yet built; per-gear
      `mock|live` switch; `MOCK` badge
- [ ] App shell: organization switcher, panel switcher by role, user menu

### 6.2 Real platform wiring

- [ ] Keycloak sign-in (OIDC + PKCE) end to end through the gateway's OIDC AuthN plugin;
      realm with verify email, forgot password, brute force, VoteHub theme
- [ ] `vh-onboarding`: self-registration → confirmation email in Mailpit → first sign-in
      as tenant admin of a new organization
- [ ] Social login with GitHub/Google (mock OIDC provider in CI)
- [ ] Account Management: root tenant, universities, faculties; users invited by tenant
      admins (Keycloak set-password email in Mailpit)
- [ ] User groups in Resource Group (create, nest, members)
- [ ] Roles via RBAC, including roles assigned to groups (or the interim PDP, ADR-0004)
- [ ] Product admin bootstrap: the pre-provisioned Platform Administrator signs in to
      `/product`
- [ ] `vh-licensing` with the three tiers and the License page

### 6.3 Panels

| Done | Panel | Real in phase 6 | Mock in phase 6 |
|------|-------|-----------------|-----------------|
| [ ] | Sign-in / sign-up | Keycloak sign-in, confirmation, reset, social; VoteHub sign-up pages | — |
| [ ] | User panel | profile, my tenant and roles | eligible elections, my participations, released results |
| [ ] | Voting panel | — | full flow incl. "already voted", "not eligible", "closed" |
| [ ] | Vote Admin | users, groups (Resource Group), sub-tenants, role assignments (if RBAC available), license | elections, builder with *Send to groups*, live dashboard (fake stream), close/reconcile/release, webhooks, audit |
| [ ] | Product Admin | tenants and users (platform APIs) | VoteHub resources, charts, audit |

- [ ] The demo scenario can be clicked through end to end (real sign-in and tenancy,
      mocked voting)
- [ ] Playwright covers the real parts

## Phase 7 — Business gears

- [ ] **Voting methods** (single, multiple, rating) with schemas
- [ ] **Election Manager** — lifecycle, scheduler, sending to Resource Group groups,
      eligibility snapshot, per-voter `invited` events, licence checks
- [ ] **Ballot Box** — acceptance, uniqueness, open and sealed ballots, outbox
- [ ] **Results Engine** — exactly-once turnout/tallies, reconciliation, quorum, release
      gate, dashboards
- [ ] **Live updates** on `results.live` (coalesced), `live-state` API; SPA switched from
      the fake stream to Event Broker SSE
- [ ] **Notification Manager** — webhooks via OAGW + CredStore, delivery history, emails
- [ ] **Product Admin** — registry and admin contracts in every gear

Each: contract → implementation → migrations → unit and DB tests → e2e → remove MSW
handlers and `MOCK` badges for that gear.

## Phase 8 — Integration, demo and hardening

- [ ] Scenario e2e (DESIGN §1 steps 1–9) green on the desktop launcher in every PR.
- [ ] Recovery demo scripted (stop/restart Results Engine) and tested.
- [ ] Live-update e2e: a vote reaches the manager's chart within 2 s with no polling;
      audience rules per event type; secret elections stream turnout only.
- [ ] Sign-up e2e: self-registration, confirmation, reset, social (mock provider).
- [ ] Scenario e2e green on **both** shapes (desktop on every PR, Kubernetes nightly).
- [ ] Helm umbrella chart; nightly run on kind with gears out of process; Event Broker and
      Flight Control replica failover.
- [ ] 10,000-voter load test; secret-ballot leak tests (API, events, logs, admin).
- [ ] Presenter guide: `docs/DEMO.md` with the script and role logins.

## Phase 9 — Production frontend (future)

- [ ] ADR for the production frontend
- [ ] `apps/web`, reusing the client and design tokens

---

## Open questions

| # | Question | Where |
|---|----------|-------|
| 1 | When do RBAC (gears-rust#4320/#6334) and AM-owned groups (#6331) land; is the interim PDP acceptable for the first demo? | ADR-0004 |
| 2 | Can License and Quota Enforcement express the tiers, or does `vh-licensing` keep its own counters for the demo? | ADR-0007 |
| 3 | Keycloak layout: one realm with organizations, or realm per university? | DESIGN §17 |
| 4 | Keep optional vote changes for open elections, or strictly one ballot? | DESIGN §17 |
| 5 | Prices of Town Hall and Referendum. | PRD §14 |
| 6 | Voter limit fixed at scheduling and raised on upgrade — confirm. | PRD §14 Q2 |
| 7 | AM self-service onboarding (verified-email users, linking brokered identities): propose upstream; VoteHub implements it in `vh-onboarding` meanwhile. | ADR-0018 |
| 8 | Event Broker for browser consumers: JOIN filters (gears-rust#5978) and per-tab subscriptions at scale; fallback relay ready. | ADR-0016 |
