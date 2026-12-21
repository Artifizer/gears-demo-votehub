# Gears inventory

| | |
|---|---|
| Status | Draft (phase 3); §1 is the input to phase 4, §2 the plan that phase 5 fills in |
| Design | [DESIGN §4](../DESIGN.md#4-platform-gears-used), [§5](../DESIGN.md#5-votehub-gears), [§7](../DESIGN.md#7-domain-model-and-storage), [§11](../DESIGN.md#11-events), [§12](../DESIGN.md#12-api-surface), [§17](../DESIGN.md#17-open-design-questions); [ADR-0004](../ADR/0004-authorization-rbac-and-resource-groups.md), [ADR-0005](../ADR/0005-gear-decomposition.md), [ADR-0007](../ADR/0007-licensing-on-platform-gears.md), [ADR-0013](../ADR/0013-voting-methods-as-plugins.md), [ADR-0014](../ADR/0014-notifications-via-oagw-and-credstore.md), [ADR-0015](../ADR/0015-deployment-profiles.md), [ADR-0016](../ADR/0016-live-dashboards-via-event-broker.md), [ADR-0018](../ADR/0018-self-service-sign-up-on-keycloak-and-am.md) |
| Requirements | VH-DEP-001…003, VH-LIVE-006, and the gear rows of constructorfabric/gears-rust#6713 |

## 1. Platform gears

Every platform gear, plugin and ToolKit crate VoteHub uses (DESIGN §4), with its
crates.io package and the **latest published version** (checked with `cargo info` on
2026-12-21). "Phase 0" says whether the phase-0 server already links it
(`Cargo.toml` `[workspace.dependencies]`, `apps/votehub-server/src/registered_gears.rs`,
`Gears.toml`). "Wired in" is the PLAN phase whose work first needs it. Phase 4 pins each
version in `Cargo.toml` and `Gears.toml` when it is wired in.

### 1.1 Edge, discovery, transport, types

| Gear / crate | crates.io package | Latest | Phase 0 | Wired in |
|--------------|-------------------|--------|---------|----------|
| Flight Control (hosts the five gears below out of process) | — (`apps/cf-gears-flight-control` in gears-rust, `publish = false`) | not published | no | 8 (Kubernetes) — gap G3 |
| API Gateway | `cf-gears-api-gateway` | 0.7.8 | yes (0.7.8) | 0 |
| Service Discovery | `cf-gears-service-discovery` | 0.4.6 | yes (0.4.6) | 0 |
| gRPC Hub | `cf-gears-grpc-hub` | 0.5.6 | yes (0.5.6) | 0 |
| Types Registry | `cf-gears-types-registry` | 0.9.1 | yes (0.9.1) | 0 |
| Types Registry SDK | `cf-gears-types-registry-sdk` | 0.7.1 | no | 5 (schema registration) |

### 1.2 Identity and access

| Gear / crate | crates.io package | Latest | Phase 0 | Wired in |
|--------------|-------------------|--------|---------|----------|
| AuthN Resolver | `cf-gears-authn-resolver` | 0.3.6 | yes (0.3.6) | 0 |
| Static AuthN plugin (phase-0 stand-in) | `cf-gears-static-authn-plugin` | 0.4.5 | yes (0.4.5) | 0; replaced in 6 |
| OIDC AuthN plugin (Keycloak JWTs) | `cf-gears-oidc-authn-plugin` | 0.6.3 | no | 6 |
| Account Management | `cf-gears-account-management` | 0.16.1 | no | 6 |
| Account Management SDK (`vh-onboarding`) | `cf-gears-account-management-sdk` | 0.10.3 | no | 6 |
| Keycloak IdP plugin (AM) | `cf-gears-keycloak-idp-plugin` | 0.2.10 | no | 6 |
| Tenant Resolver | `cf-gears-tenant-resolver` | 0.2.7 | yes (0.2.7) | 0 |
| Static TR plugin (phase-0 stand-in) | `cf-gears-static-tr-plugin` | 0.2.5 | yes (0.2.5) | 0; replaced in 6 |
| AM-backed TR plugin | — (inside `cf-gears-account-management`, `tr_plugin`, off by default) | with AM 0.16.1 | no | 6 — gap G6 |
| AuthZ Resolver | `cf-gears-authz-resolver` | 0.6.1 | yes (0.6.1) | 0 |
| AuthZ Resolver SDK (PEP in every gear) | `cf-gears-authz-resolver-sdk` | 0.8.1 | no | 5 |
| Static AuthZ plugin (phase-0 stand-in) | `cf-gears-static-authz-plugin` | 0.2.5 | yes (0.2.5) | 0 |
| TR AuthZ plugin (interim PDP, ADR-0004) | `cf-gears-tr-authz-plugin` | 0.1.31 | no | 6 |
| RBAC | — (not in gears-rust) | — | no | 6, when released — gap G1 |
| Resource Group | `cf-gears-resource-group` | 0.7.1 | no | 6 |
| Resource Group SDK | `cf-gears-resource-group-sdk` | 0.4.2 | no | 6 |

### 1.3 Events, coordination, outbound

| Gear / crate | crates.io package | Latest | Phase 0 | Wired in |
|--------------|-------------------|--------|---------|----------|
| Event Broker | `cf-gears-event-broker` | 0.7.3 | no | 7 |
| Event Broker SDK (event models, outbox producer, consumers) | `cf-gears-event-broker-sdk` | 0.7.3 | no | 5 (event types in SDK crates), 7 |
| Event Broker SQLite backend (`dev`, `e2e`) | `cf-gears-sqlite-event-broker-plugin` | 0.2.8 | no | 7 |
| Event Broker Postgres backend (desktop, Kubernetes) | `cf-gears-postgres-event-broker-plugin` | 0.1.8 | no | 7 |
| Event Broker memory backend (unit tests) | `cf-gears-memory-event-broker-plugin` | 0.1.8 | no | 7 (tests) |
| Cluster | `cf-gears-cluster` | 0.4.8 | no | 7 (see note) |
| Cluster SDK | `cf-gears-cluster-sdk` | 0.3.10 | no | 7 |
| Standalone cluster plugin (desktop) | `cf-gears-standalone-cluster-plugin` | 0.2.18 | no | 7 |
| Postgres cluster plugin (Kubernetes) | `cf-postgres-cluster-plugin` | 0.5.9 | no | 8 |
| Kubernetes cluster plugin (alternative) | `cf-k8s-cluster-plugin` | 0.1.12 | no | 8 (if chosen) |
| CredStore | `cf-gears-credstore` | 0.9.1 | no | 6 (Onboarding service-account secret), 7 (webhooks) |
| CredStore SDK | `cf-gears-credstore-sdk` | 0.2.28 | no | 6 |
| Static CredStore plugin (interim backend) | `cf-gears-static-credstore-plugin` | 0.2.25 | no | 6 |
| Vault / OpenBao CredStore plugin | — (`gears/credstore/v2/plugins/vault-credstore-plugin`, `publish = false`) | not published | no | 7 — gap G2 |
| OAGW | `cf-gears-oagw` | 0.10.2 | no | 7 |
| OAGW SDK | `cf-gears-oagw-sdk` | 0.8.1 | no | 7 |

Note on Cluster: PLAN phase 4 lists Cluster for phase 8, but Event Broker reads
`cluster-sdk` and needs a co-located cluster gear or a remote one, also in its
standalone deployment (Event Broker DESIGN "ClusterCapabilities"), and OAGW on a
database fails `init` without the cluster gear (`gears/system/oagw/oagw/Cargo.toml`,
feature `cluster`). So Cluster with the standalone plugin is wired in phase 7; phase 8
adds the Kubernetes provider.

### 1.4 Licensing and quotas

| Gear / crate | crates.io package | Latest | Phase 0 | Wired in |
|--------------|-------------------|--------|---------|----------|
| License Resolver | `cf-gears-license-resolver` | 0.3.3 | no | 6 |
| License Resolver SDK | `cf-gears-license-resolver-sdk` | 0.3.3 | no | 6 |
| Static license plugin | `cf-gears-static-license-plugin` | 0.2.3 | no | 6 (if the ADR-0007 fallback is used) |
| License Enforcement | `cf-gears-license-enforcement` | 0.3.3 | no | 6 |
| License Enforcement SDK | `cf-gears-license-enforcement-sdk` | 0.3.4 | no | 6 |
| License Enforcement default evaluator | `cf-gears-le-default-evaluator` | 0.2.3 | no | 6 |
| Quota Resolver | `cf-gears-quota-resolver` | 0.1.1 | no | 6 |
| Quota Resolver SDK | `cf-gears-quota-resolver-sdk` | 0.1.1 | no | 6 |
| Quota Enforcement | `cf-gears-quota-enforcement` | 0.6.3 | no | 6 |
| Quota Enforcement SDK | `cf-gears-quota-enforcement-sdk` | 0.5.6 | no | 6 |
| Quota Enforcement storage plugin | `cf-gears-quota-enforcement-storage-plugin` | 0.4.6 | no | 6 |
| Quota Enforcement engine (most restrictive) | `cf-gears-quota-enforcement-engine-most-restrictive` | 0.1.9 | no | 6 |

Whether these express the three tiers as designed is DESIGN §17 #2 (ADR-0007).

### 1.5 ToolKit

| Crate | crates.io package | Latest | Phase 0 | Wired in |
|-------|-------------------|--------|---------|----------|
| `toolkit` | `cf-gears-toolkit` | 0.16.1 | yes (0.16.1) | 0 |
| `toolkit_db` (secure ORM, outbox) | `cf-gears-toolkit-db` | 0.19.2 | yes (0.19.2) | 0 |
| `toolkit_contract` | `cf-gears-toolkit-contract` | 0.5.4 | no | 5 |
| `toolkit_transport_grpc` | `cf-gears-toolkit-transport-grpc` | 0.10.1 | no | 5 |
| `toolkit_security` | `cf-gears-toolkit-security` | 0.17.0 | no | 5 |
| `toolkit_gts` | `cf-gears-toolkit-gts` | 0.3.2 | no | 5 |
| `toolkit_odata` | `cf-gears-toolkit-odata` | 0.10.7 | no | 5 |
| `toolkit_canonical_errors` | `cf-gears-toolkit-canonical-errors` | 0.11.1 | no | 5 |
| `toolkit_trace_context` | `cf-gears-toolkit-trace-context` | 0.3.2 | no | 5 |
| test containers (DB tests, DESIGN §15) | — (`libs/test-containers`, `publish = false`) | not published | no | 7 — gap G7 |

### 1.6 Not a crate

| Component | How VoteHub gets it | Phase |
|-----------|---------------------|-------|
| Keycloak | container with realm import (`deploy/compose`); Helm release in Kubernetes | 0 (launcher), 6 (sign-in) |
| PostgreSQL, OpenBao, Mailpit, HTTP receiver | containers in `deploy/compose` | 0 |

### 1.7 Known gaps

| # | Gap | Effect on VoteHub | Upstream |
|---|-----|-------------------|----------|
| G1 | RBAC is not in gears-rust yet (authz plugins today: static, tenant-resolver based); AM-owned user groups are in flight | interim PDP with the static or TR AuthZ plugin and a VoteHub policy file; role screens stay `MOCK` (ADR-0004, DESIGN §17 #1) | constructorfabric/gears-rust#4320, constructorfabric/gears-rust#6334, constructorfabric/gears-rust#6331 |
| G2 | The Vault / OpenBao CredStore plugin is not published on crates.io (only a v2 plugin in the tree, `publish = false`) | static CredStore plugin on the desktop; webhook credential rotation demo blocked (ADR-0014, DESIGN §17 #7) | to be filed against CredStore (related: constructorfabric/gears-rust#5412) |
| G3 | Flight Control is an application in gears-rust, not a published crate or image | the Kubernetes shape needs an image and a Helm chart (ADR-0015, DESIGN §17 #8) | to be filed against Flight Control |
| G4 | AM self-service onboarding: AM is invite-only; its IdP contract cannot create a user with a verified email and no password, or link a brokered identity | `vh-onboarding` implements both behind `SelfSignupIdpV1` (ADR-0018, DESIGN §17 #5) | to be filed against Account Management |
| G5 | Event Broker browser consumers: JOIN filters not enforced, named consumer groups answer `501`, SSE opt-in not built, `410` for terminated subscriptions not answered | SPA filters by `subject`; backend gears use anonymous groups; fallback relay ready ([events-and-live-updates.md](events-and-live-updates.md), ADR-0016, DESIGN §17 #6) | constructorfabric/gears-rust#5978, constructorfabric/gears-rust#5702, constructorfabric/gears-rust#5984, constructorfabric/gears-rust#5977 |
| G6 | The AM-backed tenant-resolver plugin lives inside the account-management gear and is off by default | works only where AM runs in the same process (desktop); the Kubernetes shape needs the separate crate | constructorfabric/gears-rust#6532 |
| G7 | `cf-gears-test-containers` is not published | VoteHub's DB tests need their own Postgres container helper or a git dependency (not allowed in commits, AGENTS.md) | to be filed against ToolKit |

Each gap gets a linked gears-rust issue in phase 4 (PLAN phase 4); the "to be filed"
rows are filed by the VoteHub maintainers.

## 2. VoteHub gears

**This section is the plan that phase 5 fills in**: crate names, contracts, GTS types,
PEP calls and tables are proposals from DESIGN §5, §6.3, §7, §11, §12 and PLAN phase 5.
Phase 5 replaces "proposed" with the contract that compiles, ticks the PLAN row, and
records any change here.

Conventions for every gear (AGENTS.md "Gear conventions"): `gears/<name>/vh-<name>-sdk`
(contract traits, models, errors, remote client) and `gears/<name>/vh-<name>`
(implementation, DESIGN §5 layout); every contract a toolkit-contract `Api` with a REST
projection under `/cf/<gear>/v1`; canonical errors; secure ORM with `owner_tenant_id`;
events only through the outbox; schema files under `schemas/types/` and
`schemas/instances/` ([events-and-live-updates.md](events-and-live-updates.md) §2.4).

### 2.1 Election Manager

| | |
|---|---|
| Crates | `vh-elections`, `vh-elections-sdk` |
| Contract | CRUD; `schedule`, `open`, `close`, `release`, `unschedule`; eligibility (count; list for managers); `me/elections`; `get_for_voting(id)` and `is_in_snapshot(id, user)` for Ballot Box; election collections |
| REST | `GET/POST /elections`, `GET/PATCH/DELETE /elections/{id}`, `POST /elections/{id}:schedule` (`:open`, `:close`, `:release`, `:unschedule`), `GET /elections/{id}/eligibility`, `GET /me/elections` |
| GTS types owned | `gts.vh.votehub.elections.election.v1~`; `gts.cf.core.rg.group.v2~vh.votehub.elections.collection.v1~`; topics `gts.cf.core.events.topic.v1~vh.votehub.elections.lifecycle.v1`, `gts.cf.core.events.topic.v1~vh.votehub.elections.invitations.v1`; event types `gts.cf.core.events.event.v1~vh.votehub.elections.scheduled.v1~`, `gts.cf.core.events.event.v1~vh.votehub.elections.opened.v1~`, `gts.cf.core.events.event.v1~vh.votehub.elections.closed.v1~`, `gts.cf.core.events.event.v1~vh.votehub.elections.released.v1~`, `gts.cf.core.events.event.v1~vh.votehub.elections.invited.v1~`; consumer group `gts.cf.core.events.consumer_group.v1~vh.votehub.elections.manager.v1` |
| PEP | `gts.vh.votehub.elections.election.v1~`: `list`, `get` (voter eligible only, observer, auditor, election_manager, tenant_admin); `create`, `update`, `open`, `close`, `release` (election_manager collection-scoped, tenant_admin) |
| Platform deps | AuthZ Resolver SDK, Resource Group SDK (groups, collections), Account Management SDK, License Resolver SDK (`is_licensed` for secret ballots), Quota Enforcement SDK (`active_elections`), Types Registry SDK (methods), Event Broker SDK, Cluster SDK (scheduler leader) |
| Consumes | `results.outcomes` (`reconciled`, release gate), `licensing.plans` (`plan_changed`, raise voter limits) |
| Tables (`vh_elections`) | `elections`, `questions`, `options`, `eligible_groups`, `eligibility_snapshot` (unique `election_id, user_id`), outbox, `processed_events`, consumer offsets, stored anonymous consumer-group id (interim) |

### 2.2 Ballot Box

| | |
|---|---|
| Crates | `vh-ballot-box`, `vh-ballot-box-sdk` |
| Contract | `cast`; `ballot_form`; `my_participations`; `counts(election)` (participations, sealed ballots); `sealed_ballots(election)` — Results Engine only, after close, random order ([secret-ballots.md](secret-ballots.md)) |
| REST | `GET /elections/{id}/ballot-form`, `POST /elections/{id}/ballots`, `GET /me/participations` |
| GTS types owned | `gts.vh.votehub.ballot_box.ballot.v1~`; topic `gts.cf.core.events.topic.v1~vh.votehub.ballot_box.ballots.v1`; event type `gts.cf.core.events.event.v1~vh.votehub.ballot_box.accepted.v1~` |
| PEP | `gts.vh.votehub.ballot_box.ballot.v1~` `cast` (voter role **and** snapshot membership, checked separately); restricted action for `sealed_ballots` (to define) |
| Platform deps | AuthZ Resolver SDK, Event Broker SDK; Election Manager SDK and method plugins (VoteHub) |
| Tables (`vh_ballot_box`) | `participations` (unique `election_id, voter_id`), `ballots_open`, `ballots_sealed`, `voter_counters`, outbox |

### 2.3 Results Engine

| | |
|---|---|
| Crates | `vh-results`, `vh-results-sdk` |
| Contract | `live_state` (figures + `seq`); turnout; results (with reconciliation status, quorum); overview; exports; fallback SSE relay `GET /elections/{id}/live` (ADR-0016) |
| REST | `GET /elections/{id}/live-state`, `GET /elections/{id}/turnout`, `GET /elections/{id}/results`, `GET /overview`, `POST /elections/{id}/exports` |
| GTS types owned | `gts.vh.votehub.results.turnout.v1~`, `gts.vh.votehub.results.result.v1~`; topics `gts.cf.core.events.topic.v1~vh.votehub.results.live.v1`, `gts.cf.core.events.topic.v1~vh.votehub.results.outcomes.v1`; event types `gts.cf.core.events.event.v1~vh.votehub.results.turnout_updated.v1~`, `gts.cf.core.events.event.v1~vh.votehub.results.tally_updated.v1~`, `gts.cf.core.events.event.v1~vh.votehub.results.public_tally_updated.v1~`, `gts.cf.core.events.event.v1~vh.votehub.results.reconciled.v1~`, `gts.cf.core.events.event.v1~vh.votehub.results.released_to_voter.v1~`; consumer group `gts.cf.core.events.consumer_group.v1~vh.votehub.results.engine.v1` |
| PEP | `gts.vh.votehub.results.turnout.v1~` `get` (election_manager, observer, tenant_admin); `gts.vh.votehub.results.result.v1~` `get` (released: everyone who may see the election; unreleased: election_manager, observer) |
| Platform deps | AuthZ Resolver SDK, Event Broker SDK, Cluster SDK (flusher, *to confirm*); Ballot Box SDK, Election Manager SDK, method plugins |
| Consumes | `ballot_box.ballots`, `elections.lifecycle` |
| Tables (`vh_results`) | `processed_events`, `turnout` (with `seq` for live updates), `tallies`, `results`, outbox, consumer offsets |

### 2.4 Notification Manager

| | |
|---|---|
| Crates | `vh-notifications`, `vh-notifications-sdk` |
| Contract | webhooks CRUD and `test`; deliveries; messages |
| REST | `GET/POST/PATCH/DELETE /webhooks`, `POST /webhooks/{id}:test`, `GET /deliveries`, `GET /messages` |
| GTS types owned | `gts.vh.votehub.notifications.webhook.v1~`; consumer group `gts.cf.core.events.consumer_group.v1~vh.votehub.notifications.dispatcher.v1` |
| PEP | `gts.vh.votehub.notifications.webhook.v1~` `configure` (tenant_admin); deliveries readable by auditors (resource type to define) |
| Platform deps | AuthZ Resolver SDK, Event Broker SDK, OAGW SDK, CredStore SDK (credential references only), Account Management SDK (recipients) |
| Consumes | `elections.lifecycle`, `elections.invitations`, `results.outcomes` |
| Tables (`vh_notifications`) | `webhook_endpoints` (`credential_ref`, never the secret), `deliveries`, `messages`, `processed_events`, consumer offsets |

### 2.5 Voting methods

| | |
|---|---|
| Crates | `vh-method-single`, `vh-method-multiple`, `vh-method-rating` (`gears/methods/vh-method-<name>`) |
| Contract | `VotingMethodV1`: `config_schema`, `ballot_schema`, `result_schema`, `validate_config`, `validate_choice`, `count(choices) -> result` (ADR-0013) |
| GTS types owned | plugin type `gts.cf.core.toolkit.plugin.v1~vh.votehub.methods.voting_method.v1~`; instances `gts.cf.core.toolkit.plugin.v1~vh.votehub.methods.voting_method.v1~vh.votehub.methods.single_choice.v1`, `gts.cf.core.toolkit.plugin.v1~vh.votehub.methods.voting_method.v1~vh.votehub.methods.multiple_choice.v1`, `gts.cf.core.toolkit.plugin.v1~vh.votehub.methods.voting_method.v1~vh.votehub.methods.rating.v1` |
| PEP | none (in-process plugins called by gears that already checked access) |
| Platform deps | Types Registry SDK, `toolkit_gts` |
| Tables | none |

### 2.6 Onboarding

| | |
|---|---|
| Crates | `vh-onboarding` (public routes; no SDK planned in PLAN) |
| Contract | `POST /signups` (email + password), `POST /signups/social` (brokered token + organization name), `GET /config`; `SelfSignupIdpV1` implemented for Keycloak (ADR-0018) |
| GTS types owned | none planned |
| PEP | none (public routes, rate-limited); calls AM, RBAC and Licensing with its service account |
| Platform deps | Account Management SDK, Keycloak IdP plugin (through AM), CredStore SDK (service-account secret), Licensing SDK (VoteHub) |
| Tables (`vh_onboarding`, proposed) | sign-up attempts keyed by sign-up id (idempotency and compensation, DESIGN §6.5) |

### 2.7 Licensing

| | |
|---|---|
| Crates | `vh-licensing`, `vh-licensing-sdk` |
| Contract | catalog; license of an account (get, change plan); provision account on `show_of_hands` (Onboarding) |
| REST | `GET /catalog`, `GET/PUT /license` |
| GTS types owned | licensed resource `gts.cf.core.lic.res.v1~vh.votehub.elections.secret_ballots.v1~`; topic `gts.cf.core.events.topic.v1~vh.votehub.licensing.plans.v1`; event type `gts.cf.core.events.event.v1~vh.votehub.licensing.plan_changed.v1~`; quota metric id for `active_elections` (to define) |
| PEP | licence plan change: tenant_admin; product_admin from the root tenant (resource type to define) |
| Platform deps | License Enforcement SDK (grants), Quota Enforcement SDK (caps), License / Quota Resolver SDKs, Account Management SDK, AuthZ Resolver SDK, Event Broker SDK |
| Tables (`vh_licensing`) | `account_plans`, outbox; catalog from `config/licensing.yaml` |

### 2.8 Product Admin

| | |
|---|---|
| Crates | `vh-product-admin` (PLAN); the `AdminResourcesV1` trait every gear implements needs a shared home (see open points) |
| Contract | admin-resource registry; cross-tenant search; get and update metadata with validation; overview; audit. Every gear implements `AdminResourcesV1` (describe, list, get, update) |
| REST | `GET /resources`, `GET /resources/{type}?q=`, `GET/PATCH /resources/{type}/{id}`, `GET /overview`, `GET /audit` |
| GTS types owned | `gts.vh.votehub.audit.record.v1~`; admin resource types under the pattern `gts.vh.votehub.admin.*`, one per resource (for example `gts.vh.votehub.admin.election.v1~`, proposed) |
| PEP | `gts.vh.votehub.admin.*` per action (product_admin; product_support read-only), granted only at the root tenant; `gts.vh.votehub.audit.record.v1~` `list` (auditor, tenant_admin) |
| Platform deps | AuthZ Resolver SDK, Account Management SDK, every VoteHub SDK |
| Consumes | `elections.lifecycle` for overview statistics (DESIGN §11.1; no consumer group in §11.2) |
| Tables (`vh_product_admin`) | `admin_audit` (append-only) |

### 2.9 Phase 5 checklist per gear

* SDK crate with the contract trait, models and errors; implementation crate with REST
  stubs answering `501` (enough for the merged OpenAPI and the mock's MSW handlers).
* Schema files for owned GTS types, registered at gear start; `make gts-check` green.
* PEP calls listed in the table above present on every endpoint.
* Migrations planned (tables above); written in phase 7.
* Gear registered in the server (AGENTS.md "Registering a gear"); `make gears-sync` green.

## 3. Open points

* Home of the `VotingMethodV1` trait and of the plugin type schema (a `vh-method-sdk`
  crate or `vh-elections-sdk`): DESIGN §5 and ADR-0013 do not name one.
* Home of `AdminResourcesV1`: PLAN lists only `vh-product-admin`, but every gear
  implements the trait, so it belongs in an SDK crate (`vh-product-admin-sdk`).
* Resource types not yet named in DESIGN §6.3: webhook deliveries, licence, and the
  `sealed_ballots` restriction.
* Gaps G1–G7 above, and DESIGN §17 #1, #2, #5, #6, #7, #8.
