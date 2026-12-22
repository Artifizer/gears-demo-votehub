# Gears inventory

| | |
|---|---|
| Status | §1 updated in phase 4 (what the server links); §2 is the plan that phase 5 fills in |
| Design | [DESIGN §4](../DESIGN.md#4-platform-gears-used), [§5](../DESIGN.md#5-votehub-gears), [§7](../DESIGN.md#7-domain-model-and-storage), [§11](../DESIGN.md#11-events), [§12](../DESIGN.md#12-api-surface), [§17](../DESIGN.md#17-open-design-questions); [ADR-0004](../ADR/0004-authorization-rbac-and-resource-groups.md), [ADR-0005](../ADR/0005-gear-decomposition.md), [ADR-0007](../ADR/0007-licensing-on-platform-gears.md), [ADR-0013](../ADR/0013-voting-methods-as-plugins.md), [ADR-0014](../ADR/0014-notifications-via-oagw-and-credstore.md), [ADR-0015](../ADR/0015-deployment-profiles.md), [ADR-0016](../ADR/0016-live-dashboards-via-event-broker.md), [ADR-0018](../ADR/0018-self-service-sign-up-on-keycloak-and-am.md) |
| Requirements | VH-DEP-001…003, VH-LIVE-006, and the gear rows of constructorfabric/gears-rust#6713 |

## 1. Platform gears

Every platform gear, plugin and ToolKit crate VoteHub uses (DESIGN §4), with its
crates.io package and the **latest published version** (checked with `cargo info` on
2026-12-21). "Server" says what phase 4 did with it: **linked** into `votehub-server`
(`[workspace.dependencies]`, `apps/votehub-server/Cargo.toml`, `registered_gears.rs`,
every environment of `Gears.toml`, configured in `config/*.yaml`; every linked gear
starts), **pinned** in `[workspace.dependencies]` only (an SDK or library used from
phase 5, or a gear kept out for a reason given below), or **no** (not on crates.io).
"Wired in" is the PLAN phase whose work first needs it working end to end. Gaps found
while wiring are in [PLATFORM-GAPS.md](../PLATFORM-GAPS.md).

### 1.1 Edge, discovery, transport, types

| Gear / crate | crates.io package | Latest | Server | Wired in |
|--------------|-------------------|--------|---------|----------|
| Flight Control (hosts the five gears below out of process) | — (`apps/cf-gears-flight-control` in gears-rust, `publish = false`) | not published | no | 8 (Kubernetes) — [PG-10](../PLATFORM-GAPS.md#pg-10) |
| API Gateway | `cf-gears-api-gateway` | 0.7.8 | linked (0.7.8) | 0 |
| Service Discovery | `cf-gears-service-discovery` | 0.4.6 | linked (0.4.6) | 0 |
| gRPC Hub | `cf-gears-grpc-hub` | 0.5.6 | linked (0.5.6) | 0 |
| Types Registry | `cf-gears-types-registry` | 0.9.1 | linked (0.9.1) | 0 |
| Types Registry SDK | `cf-gears-types-registry-sdk` | 0.7.1 | pinned (0.7.1) | 5 (schema registration) |

### 1.2 Identity and access

| Gear / crate | crates.io package | Latest | Server | Wired in |
|--------------|-------------------|--------|---------|----------|
| AuthN Resolver | `cf-gears-authn-resolver` | 0.3.6 | linked (0.3.6) | 0 |
| Static AuthN plugin (`dev`/`e2e` tokens) | `cf-gears-static-authn-plugin` | 0.4.5 | linked (0.4.5) | 0; `config/docker.yaml` uses OIDC since 6 |
| OIDC AuthN plugin (Keycloak JWTs) | `cf-gears-oidc-authn-plugin` | 0.6.3 | linked (0.6.3) | 6 |
| Account Management | `cf-gears-account-management` | 0.16.1 | linked (0.16.1) | 6 |
| Account Management SDK (`vh-onboarding`) | `cf-gears-account-management-sdk` | 0.10.3 | pinned (0.10.3) | 6 |
| Keycloak IdP plugin (AM) | `cf-gears-keycloak-idp-plugin` | 0.2.10 | linked (0.2.10), enabled in `config/docker.yaml` | 6 |
| Static IdP plugin (echo; AM root bootstrap in `dev`/`e2e`) | `cf-gears-static-idp-plugin` | 0.1.28 | linked (0.1.28) | 4 — [PG-14](../PLATFORM-GAPS.md#pg-14) |
| Tenant Resolver | `cf-gears-tenant-resolver` | 0.2.7 | linked (0.2.7) | 0 |
| Static TR plugin (phase-0 stand-in) | `cf-gears-static-tr-plugin` | 0.2.5 | no: replaced in phase 6 | 0–5 |
| AM-backed TR plugin | — (inside `cf-gears-account-management`, `tr_plugin`, off by default) | with AM 0.16.1 | in AM, on | 6 — [PG-20](../PLATFORM-GAPS.md#pg-20) |
| AuthZ Resolver | `cf-gears-authz-resolver` | 0.6.1 | linked (0.6.1) | 0 |
| AuthZ Resolver SDK (PEP in every gear) | `cf-gears-authz-resolver-sdk` | 0.8.1 | pinned (0.8.1) | 5 |
| Static AuthZ plugin (phase-0 stand-in) | `cf-gears-static-authz-plugin` | 0.2.5 | no: replaced in phase 6 | 0–5 |
| TR AuthZ plugin (no roles; `vh-access` is the interim PDP) | `cf-gears-tr-authz-plugin` | 0.1.31 | no: replaced in phase 6 | 0–5 |
| RBAC | — (not in gears-rust) | — | no | 6, when released — [PG-02](../PLATFORM-GAPS.md#pg-02) |
| Resource Group | `cf-gears-resource-group` | 0.7.1 | linked (0.7.1) | 6 |
| Resource Group SDK | `cf-gears-resource-group-sdk` | 0.4.2 | pinned (0.4.2) | 6 |

### 1.3 Events, coordination, outbound

| Gear / crate | crates.io package | Latest | Server | Wired in |
|--------------|-------------------|--------|---------|----------|
| Event Broker | `cf-gears-event-broker` | 0.7.3 | linked (0.7.3) | 7 |
| Event Broker SDK (event models, outbox producer, consumers) | `cf-gears-event-broker-sdk` | 0.7.3 | pinned (0.7.3) | 5 (event types in SDK crates), 7 |
| Event Broker SQLite backend (`dev`, `e2e`) | `cf-gears-sqlite-event-broker-plugin` | 0.2.8 | inside Event Broker | 7 |
| Event Broker Postgres backend (desktop, Kubernetes) | `cf-gears-postgres-event-broker-plugin` | 0.1.8 | inside Event Broker | 7 |
| Event Broker memory backend (unit tests) | `cf-gears-memory-event-broker-plugin` | 0.1.8 | inside Event Broker (`e2e`) | 4 (`e2e`) |
| Cluster | `cf-gears-cluster` | 0.4.8 | linked (0.4.8) | 7 (see note) |
| Cluster SDK | `cf-gears-cluster-sdk` | 0.3.10 | pinned (0.3.10) | 7 |
| Standalone cluster plugin (desktop) | `cf-gears-standalone-cluster-plugin` | 0.2.18 | linked (0.2.18) | 7 |
| Postgres cluster plugin (Kubernetes) | `cf-postgres-cluster-plugin` | 0.5.9 | inside Cluster | 8 |
| Kubernetes cluster plugin (alternative) | `cf-k8s-cluster-plugin` | 0.1.12 | no | 8 (if chosen) |
| CredStore | `cf-gears-credstore` | 0.9.1 | linked (0.9.1) | 6 (Onboarding service-account secret), 7 (webhooks) |
| CredStore SDK | `cf-gears-credstore-sdk` | 0.2.28 | pinned (0.2.28) | 6 |
| Static CredStore plugin (interim backend) | `cf-gears-static-credstore-plugin` | 0.2.25 | linked (0.2.25) | 6 |
| Vault / OpenBao CredStore plugin | — (`gears/credstore/v2/plugins/vault-credstore-plugin`, `publish = false`) | not published | no | 7 — [PG-09](../PLATFORM-GAPS.md#pg-09) |
| OAGW | `cf-gears-oagw` | 0.10.2 | pinned (0.10.2); not linked: [PG-01](../PLATFORM-GAPS.md#pg-01) | 7 |
| OAGW SDK | `cf-gears-oagw-sdk` | 0.8.1 | pinned (0.8.1) | 7 |

Note on Cluster: Event Broker reads `cluster-sdk` and needs a co-located cluster gear
or a remote one, also in its standalone deployment (Event Broker DESIGN
"ClusterCapabilities"); Quota Enforcement elects its sweepers through it; OAGW on a
database fails `init` without it (feature `cluster`). Phase 4 links Cluster with the
standalone plugin and serves the `event-broker` and `quota-enforcement` profiles from it
([PG-21](../PLATFORM-GAPS.md#pg-21)); phase 8 adds the Kubernetes provider.

### 1.4 Licensing and quotas

| Gear / crate | crates.io package | Latest | Server | Wired in |
|--------------|-------------------|--------|---------|----------|
| License Resolver | `cf-gears-license-resolver` | 0.3.3 | linked (0.3.3) | 6 |
| License Resolver SDK | `cf-gears-license-resolver-sdk` | 0.3.3 | pinned (0.3.3) | 6 |
| Static license plugin | `cf-gears-static-license-plugin` | 0.2.3 | pinned (0.2.3); not linked: License Enforcement is the License Resolver backend | 6 (if the ADR-0007 fallback is used) |
| License Enforcement | `cf-gears-license-enforcement` | 0.3.3 | linked (0.3.3) | 6 |
| License Enforcement SDK | `cf-gears-license-enforcement-sdk` | 0.3.4 | pinned (0.3.4) | 6 |
| License Enforcement default evaluator | `cf-gears-le-default-evaluator` | 0.2.3 | linked (0.2.3) | 6 |
| License Enforcement admission plugin (required) | `cf-gears-le-issue-admission-plugin` | 0.1.7 | linked (0.1.7) | 6 |
| Quota Resolver | `cf-gears-quota-resolver` | 0.1.1 | linked (0.1.1) | 6 |
| Quota Resolver SDK | `cf-gears-quota-resolver-sdk` | 0.1.1 | pinned (0.1.1) | 6 |
| Quota Enforcement | `cf-gears-quota-enforcement` | 0.6.3 | linked (0.6.3) | 6 |
| Quota Enforcement SDK | `cf-gears-quota-enforcement-sdk` | 0.5.6 | pinned (0.5.6) | 6 |
| Quota Enforcement storage plugin | `cf-gears-quota-enforcement-storage-plugin` | 0.4.6 | linked (0.4.6) | 6 |
| Quota Enforcement engine (most restrictive) | `cf-gears-quota-enforcement-engine-most-restrictive` | 0.1.9 | linked (0.1.9) | 6 |

Whether these express the three tiers as designed is DESIGN §17 #2 (ADR-0007).

### 1.5 ToolKit

| Crate | crates.io package | Latest | Server | Wired in |
|-------|-------------------|--------|---------|----------|
| `toolkit` | `cf-gears-toolkit` | 0.16.1 | linked (0.16.1) | 0 |
| `toolkit_db` (secure ORM, outbox) | `cf-gears-toolkit-db` | 0.19.2 | linked (0.19.2) | 0 |
| `toolkit_contract` | `cf-gears-toolkit-contract` | 0.5.4 | pinned (0.5.4) | 5 |
| `toolkit_transport_grpc` | `cf-gears-toolkit-transport-grpc` | 0.10.1 | pinned (0.10.1) | 5 |
| `toolkit_security` | `cf-gears-toolkit-security` | 0.17.0 | pinned (0.17.0) | 5 |
| `toolkit_gts` | `cf-gears-toolkit-gts` | 0.3.2 | pinned (0.3.2) | 5 |
| `toolkit_odata` | `cf-gears-toolkit-odata` | 0.10.7 | pinned (0.10.7) | 5 |
| `toolkit_canonical_errors` | `cf-gears-toolkit-canonical-errors` | 0.11.1 | pinned (0.11.1) | 5 |
| `toolkit_trace_context` | `cf-gears-toolkit-trace-context` | 0.3.2 | pinned (0.3.2) | 5 |
| test containers (DB tests, DESIGN §15) | — (`libs/test-containers`, `publish = false`) | not published | no | 7 — [PG-26](../PLATFORM-GAPS.md#pg-26) |

### 1.6 Not a crate

| Component | How VoteHub gets it | Phase |
|-----------|---------------------|-------|
| Keycloak | container with realm import (`deploy/compose`); a pod of the Helm chart in Kubernetes | 0 (launcher), 6 (sign-in), 8 (Kubernetes) |
| PostgreSQL, OpenBao, Mailpit, HTTP receiver | containers in `deploy/compose`; pods of `deploy/helm/votehub`, without OpenBao | 0, 8 (Kubernetes) |

### 1.7 Known gaps

Phase 4 moved the gap list to [PLATFORM-GAPS.md](../PLATFORM-GAPS.md), with an ID,
severity, the component to change and the upstream issue for each (PG-01 to PG-27; PG-16
and PG-24 withdrawn after re-validation). The gaps G1–G7 of phase 3 map to it as follows:

| Phase 3 | Gap | Now |
|---------|-----|-----|
| G1 | RBAC and AM-owned user groups | [PG-02](../PLATFORM-GAPS.md#pg-02), [PG-04](../PLATFORM-GAPS.md#pg-04) |
| G2 | Vault / OpenBao CredStore plugin not published | [PG-09](../PLATFORM-GAPS.md#pg-09) |
| G3 | Flight Control not published as an image | [PG-10](../PLATFORM-GAPS.md#pg-10) |
| G4 | AM self-service onboarding | [PG-03](../PLATFORM-GAPS.md#pg-03) |
| G5 | Event Broker browser and backend consumers | [PG-07](../PLATFORM-GAPS.md#pg-07), [PG-08](../PLATFORM-GAPS.md#pg-08) (also constructorfabric/gears-rust#5984, SSE opt-in) |
| G6 | AM-backed tenant-resolver plugin inside AM | [PG-20](../PLATFORM-GAPS.md#pg-20) |
| G7 | `test-containers` not published | [PG-26](../PLATFORM-GAPS.md#pg-26) |

New in phase 4, found while wiring: [PG-01](../PLATFORM-GAPS.md#pg-01) (OAGW and License
Enforcement cannot share a process, so OAGW is not linked yet),
[PG-12](../PLATFORM-GAPS.md#pg-12) to [PG-15](../PLATFORM-GAPS.md#pg-15),
[PG-21](../PLATFORM-GAPS.md#pg-21) to [PG-23](../PLATFORM-GAPS.md#pg-23), and
[PG-27](../PLATFORM-GAPS.md#pg-27).

## 2. VoteHub gears

Every gear below compiles, is linked into `votehub-server` and is listed
in every environment of `Gears.toml` and `config/*.yaml`. All of them are implemented; only
the export of results answers `501 Unimplemented` (after the MVP). The merged OpenAPI document is exported to
[`docs/api/openapi.json`](../api/openapi.json) (`make openapi`, `make openapi-check`).

Conventions for every gear (AGENTS.md "Gear conventions"): `gears/<name>/vh-<name>-sdk`
(contract trait, REST projection, models, resource errors, GTS identifiers and PEP
actions in the `gts` module, generated REST client behind the `rest-client` feature) and
`gears/<name>/vh-<name>` (DESIGN §5 layout: `api/rest`, `contract` (the in-process
client), `domain` (service with the PEP calls), `infra/storage` and `infra/events`
(planned tables and events, as module docs), `config.rs`, `gear.rs`, and the `gts` module). GTS
documents live under `schemas/types/` and `schemas/instances/` of the gear crate and are
published by `#[toolkit::gear(gts_publication(..))]` before any gear's `init`.

Shared pieces in `libs/vh-gear-support`:

* `gts`: the `gts_files!` list of a gear's schema files and their parsing (file named
  after its id);
* `pep::authorize`: the one PEP call (`access_scope_with`, constraints not required in
  phase 5) and its mapping to canonical errors;
* `admin`: the phase-5 `AdminResourcesV1` provider each gear registers;
* `testing` (feature `test-util`): admission of a gear's documents (in the Types
  Registry mock, and validated against their type chain with the `gts` crate), a
  recording PDP, and file-list checks.

Custom methods (`POST …/{id}:verb`): the axum router linked today cannot mix a path
parameter with literal text in one segment (gears-rust#4463, PG-28). The methods are
`#[server_manual]` in the projection; the gear serves them on a bare `POST …/{id}` route
that splits the suffix (as Event Broker does for `:seek`), and the generated client still
calls `…/{id}:verb`.

Every gear except Onboarding and the voting methods owns admin resource types
(`gts.vh.votehub.admin.*`, [product-administration.md](product-administration.md) §2)
and a provider plugin instance, for example
`gts.cf.toolkit.plugins.plugin.v1~vh.votehub.admin.resource_provider.v1~vh.votehub.elections.admin_provider.v1`.
Every resource type below, admin types included, is published with one permission
instance per action, for example
`gts.cf.toolkit.authz.permission.v1~vh.votehub.elections.election_open.v1`: the input of
the RBAC role definitions ([authorization.md](authorization.md) §5). The grammar,
without the leading `gts` prefix:

```text gts-ignore
provider:    cf.toolkit.plugins.plugin.v1~vh.votehub.admin.resource_provider.v1~vh.votehub.<namespace>.admin_provider.v1
permission:  cf.toolkit.authz.permission.v1~vh.votehub.<namespace>.<resource>_<action>.v1
event type:  cf.core.events.event.v1~vh.votehub.<namespace>.<event>.v1~
```

### 2.1 Election Manager

| | |
|---|---|
| Crates | `vh-elections`, `vh-elections-sdk` (gear `elections`) |
| Contract | `ElectionsApi`: `create_election`, `list_elections`, `get_election`, `update_election`, `delete_election`, `schedule_election`, `unschedule_election`, `open_election`, `close_election`, `release_election`, `get_eligibility` (count; members for managers), `my_elections`; internal `get_for_voting`, `is_in_snapshot` (Ballot Box) |
| REST (`/cf/elections/v1`) | `GET/POST /elections`, `GET/PATCH/DELETE /elections/{id}`, `POST /elections/{id}:schedule` (`:unschedule`, `:open`, `:close`, `:release`; one manual route), `GET /elections/{id}/eligibility`, `GET /me/elections`; internal `GET /elections/{id}/voting-view`, `GET /elections/{id}/snapshot/{user_id}` |
| GTS types owned | `gts.vh.votehub.elections.election.v1~`, `gts.vh.votehub.elections.eligibility.v1~`; Resource Group type `gts.cf.core.rg.group.v1~vh.votehub.elections.collection.v1~` with membership `gts.cf.core.rg.group_membership.v1~vh.votehub.elections.collection_member.v1~`; topics `gts.cf.core.events.topic.v1~vh.votehub.elections.lifecycle.v1`, `gts.cf.core.events.topic.v1~vh.votehub.elections.invitations.v1`; event types `scheduled`, `unscheduled`, `opened`, `closed`, `released`, `invited` (for example `gts.cf.core.events.event.v1~vh.votehub.elections.opened.v1~`); admin type `gts.vh.votehub.admin.election.v1~`; also publishes the voting-method plugin type of `vh-methods-sdk` |
| PEP | election: `list`, `get`, `list_eligible`, `get_eligible`, `create`, `update`, `delete`, `schedule`, `unschedule`, `open`, `close`, `release`; eligibility: `get`, `list` |
| Depends on | AuthZ Resolver, Tenant Resolver, Resource Group, Event Broker, Types Registry; `vh-access` (who holds `voter`), `vh-licensing` (limits, active elections), the voting methods; `vh-results` at the release |
| Behaviour | eligible voters are the members of the chosen groups who hold `voter` in the election's tenant. The gear reads them, takes licence units and publishes as its own service identity, the configured `election_service` ([authorization.md](authorization.md#5-configuration)). `release` asks the Results Engine in the caller's name and answers `400` until the totals are compared (`NOT_RECONCILED`) or when they differ (`RESULTS_MISMATCH`) |
| Consumes | nothing: the Results Engine is asked at the release. Plan upgrades are picked up by reading the licence every `limits_interval_secs` |
| Tables | `vh_elections_elections` (with a `revision` for conditional updates), `vh_elections_questions`, `vh_elections_options`, `vh_elections_eligible_groups`, `vh_elections_eligibility_snapshot` (unique `election_id, user_id`), the ToolKit outbox and the broker's producer registration |

### 2.2 Ballot Box

| | |
|---|---|
| Crates | `vh-ballot-box`, `vh-ballot-box-sdk` (gear `ballot-box`) |
| Contract | `BallotBoxApi`: `get_ballot_form` (from the opening on: status, questions, the caller's participation and, for open ballots, their own choices), `cast_ballot`, `my_participations`; internal `count_ballots`, `list_sealed_ballots` (Results Engine) |
| REST (`/cf/ballot-box/v1`) | `GET /elections/{election_id}/ballot-form`, `POST /elections/{election_id}/ballots`, `GET /me/participations`; internal `GET /elections/{election_id}/counts`, `GET /elections/{election_id}/sealed-ballots` |
| GTS types owned | `gts.vh.votehub.ballot_box.ballot.v1~`, `gts.vh.votehub.ballot_box.ballot_form.v1~`, `gts.vh.votehub.ballot_box.participation.v1~`, `gts.vh.votehub.ballot_box.sealed_ballot.v1~`; topic `gts.cf.core.events.topic.v1~vh.votehub.ballot_box.ballots.v1`; event type `gts.cf.core.events.event.v1~vh.votehub.ballot_box.accepted.v1~`; admin type `gts.vh.votehub.admin.ballot_counter.v1~` |
| PEP | ballot form `get`; ballot `cast` (Election Manager checks the snapshot separately); participation `list`; sealed ballot `count`, `list`: the Results Engine's identity only |
| Depends on | AuthZ Resolver, Event Broker, Types Registry; `vh-elections` (who may vote on what, asked in the caller's name), the voting methods |
| Behaviour | participation, place in the voter limit, ballot and event are one transaction. The gear publishes as its own service identity, the configured `ballot_service` ([authorization.md](authorization.md#5-configuration)) |
| Consumes | nothing: Election Manager is asked at every ballot |
| Tables | `vh_ballot_box_participations` (unique `election_id, voter_id`), `vh_ballot_box_ballots_open`, `vh_ballot_box_ballots_pending`, `vh_ballot_box_ballots_sealed`, `vh_ballot_box_voter_counters`, the ToolKit outbox and the broker's producer registration |

### 2.3 Results Engine

| | |
|---|---|
| Crates | `vh-results`, `vh-results-sdk` (gear `results`) |
| Contract | `ResultsApi`: `get_live_state` (figures + `seq`), `get_turnout`, `get_results` (stage `provisional`/`reconciled`/`released`, quorum, the compared totals for staff), `list_turnout`, `get_overview`, `create_export` (`501`, after the MVP). The fallback SSE relay `GET /elections/{id}/live` (ADR-0016) is a streaming route the contract macros do not describe; it is not built |
| REST (`/cf/results/v1`) | `GET /elections/{election_id}/live-state`, `/turnout`, `/results`, `GET /turnout` (all elections, paged), `GET /overview`, `POST /elections/{election_id}/exports` |
| GTS types owned | `gts.vh.votehub.results.turnout.v1~`, `gts.vh.votehub.results.result.v1~`, `gts.vh.votehub.results.overview.v1~`, `gts.vh.votehub.results.export.v1~`; topics `gts.cf.core.events.topic.v1~vh.votehub.results.live.v1` (retention one day), `gts.cf.core.events.topic.v1~vh.votehub.results.outcomes.v1`; event types `turnout_updated`, `tally_updated`, `public_tally_updated`, `reconciled`, `released_to_voter` (`vh.votehub.results.<event>.v1~` under the event base); admin type `gts.vh.votehub.admin.result.v1~` |
| PEP | turnout `get`; result `get` (released) / `get_unreleased`; overview `get`; export `create` |
| Depends on | AuthZ Resolver, Event Broker, Types Registry; `vh-elections` and `vh-ballot-box` (elections, stored ballots), the voting methods |
| Behaviour | an event, its effect and its offset are one transaction. Ballot Box's stored ballots decide at closing; tallies of secret ballots appear only when the totals match and at least `min_secret_ballots` (3) were cast. The gear works as its own service identity, the configured `results_service` ([authorization.md](authorization.md#5-configuration)) |
| Consumes | `ballot_box.ballots`, `elections.lifecycle`, through an anonymous group whose id it stores; later the consumer group `gts.cf.core.events.consumer_group.v1~vh.votehub.results.engine.v1` |
| Tables | `vh_results_figures` (with `seq` and a `revision`), `vh_results_tallies`, `vh_results_turnout_hours`, `vh_results_processed_events`, `vh_results_consumer_groups`, `evbk_consumer_offsets`, the ToolKit outbox and the broker's producer registration |

### 2.4 Notification Manager

| | |
|---|---|
| Crates | `vh-notifications`, `vh-notifications-sdk` (gear `notifications`) |
| Contract | `NotificationsApi`: `list_webhooks`, `create_webhook`, `get_webhook`, `update_webhook`, `delete_webhook`, `test_webhook`, `list_deliveries`, `list_messages`. The signing secret is write-only (`Debug` redacted); responses carry `credential_ref` only |
| REST (`/cf/notifications/v1`) | `GET/POST /webhooks`, `GET/PATCH/DELETE /webhooks/{id}`, `POST /webhooks/{id}:test` (manual route), `GET /deliveries`, `GET /messages` |
| GTS types owned | `gts.vh.votehub.notifications.webhook.v1~`, `gts.vh.votehub.notifications.delivery.v1~`, `gts.vh.votehub.notifications.message.v1~`; admin types `gts.vh.votehub.admin.webhook_endpoint.v1~`, `gts.vh.votehub.admin.delivery.v1~` |
| PEP | webhook `list`, `get`, `configure`; delivery `list`; message `list` |
| Behaviour | an event of an organization reaches its webhooks and those of the organizations above it. Requests carry an HMAC-SHA-256 signature, are repeated with growing pauses and limited per organization; only public HTTPS addresses and the configured `trusted_origins` are called. Mails go to voters when invited, before the end and at the release. The gear works as its own identity (`notification_service`) and sends requests itself behind the `Outbound` port until OAGW can be linked ([PG-01](../PLATFORM-GAPS.md#pg-01)) |
| Consumes | `elections.lifecycle`, `elections.invitations`, `results.outcomes`, through an anonymous group whose id it stores; later the consumer group `gts.cf.core.events.consumer_group.v1~vh.votehub.notifications.dispatcher.v1` |
| Tables | `vh_notifications_webhooks` (`credential_ref`, never the secret), `vh_notifications_deliveries`, `vh_notifications_messages`, `vh_notifications_processed_events`, `vh_notifications_consumer_groups`, `evbk_consumer_offsets` |

### 2.5 Voting methods

| | |
|---|---|
| Crates | `vh-methods-sdk`; gears `vh-method-single`, `vh-method-multiple`, `vh-method-rating` (`gears/methods/`, gears `method-single`, `method-multiple`, `method-rating`) |
| Contract | `VotingMethodV1` (sync trait): `method_type`, `display_name`, `config_schema`, `ballot_schema`, `result_schema`, `validate_config`, `validate_choice`, `count` (ADR-0013). A rating counts scores up to 100; an option nobody rated has no average |
| GTS types owned | plugin type `gts.cf.toolkit.plugins.plugin.v1~vh.votehub.methods.voting_method.v1~` (file in `vh-methods-sdk`, published by Election Manager); instances `gts.cf.toolkit.plugins.plugin.v1~vh.votehub.methods.voting_method.v1~vh.votehub.methods.single_choice.v1`, `…~vh.votehub.methods.multiple_choice.v1`, `…~vh.votehub.methods.rating.v1`, built from the trait's schemas and published by each method gear |
| Discovery | each method gear registers its `VotingMethodV1` in the `ClientHub` scoped by its instance id |
| PEP | none (in-process plugins called by gears that already checked access) |
| Tables | none |

### 2.6 Onboarding

| | |
|---|---|
| Crates | `vh-onboarding`, `vh-onboarding-sdk` (gear `onboarding`) |
| Contract | `OnboardingApi`: `create_signup`, `complete_social_signup`, `get_signup_config` (all `#[anonymous]`), `invite_user`, `create_github_import`, `invite_github_members`; `SelfSignupIdpV1` implemented for Keycloak (ADR-0018, PG-03). Passwords and tokens are write-only (`Debug` redacted) |
| REST (`/cf/onboarding/v1`) | `POST /signups`, `POST /signups/social`, `POST /invitations`, `POST /github-imports`, `POST /github-imports/{id}/invitations`, `GET /config` |
| Behaviour | creates tenant, user, roles and plan in order; a failed step removes what was created ([users-and-groups.md](users-and-groups.md)). Loads the demo data (with collections and elections) at start when `demo_data` is set: ballots are cast in the name of their voters, elections closed and released in that of the organization's manager, so `platform_operator` needs no right to either |
| GTS types owned | `gts.vh.votehub.onboarding.signup.v1~`, `gts.vh.votehub.onboarding.invitation.v1~` |
| PEP | invitation `create`, also for imports from GitHub; the anonymous routes are rate-limited per address and email, in memory. Acts on other gears as the configured `platform_operator` |
| Tables | none |

### 2.7 Licensing

| | |
|---|---|
| Crates | `vh-licensing`, `vh-licensing-sdk` (gear `licensing`) |
| Contract | `LicensingApi`: `get_catalog`, `get_license`, `change_plan`; internal `provision_account` (Onboarding), `get_tenant_license`, `allocate_active_election`, `return_active_election` (Election Manager) |
| REST (`/cf/licensing/v1`) | `GET /catalog`, `GET/PUT /license`; internal `POST /accounts`, `GET /tenants/{tenant_id}/license`, `POST /active-elections`, `DELETE /active-elections/{election_id}` |
| GTS types owned | `gts.vh.votehub.licensing.catalog.v1~`, `gts.vh.votehub.licensing.license.v1~`; licensed resource `gts.cf.core.lic.res.v1~vh.votehub.elections.secret_ballots.v1~`; topic `gts.cf.core.events.topic.v1~vh.votehub.licensing.plans.v1`; event type `gts.cf.core.events.event.v1~vh.votehub.licensing.plan_changed.v1~` (subject: the account's AM tenant); admin type `gts.vh.votehub.admin.account_plan.v1~` |
| PEP | catalog `get`; license `get`, `update` (plan change, provisioning), `allocate` |
| Tables | `vh_licensing_account_plans`; for the active elections, until Quota Enforcement counts them, `vh_licensing_usage` and `vh_licensing_active_elections`. The catalog is configuration |

### 2.8 Product Admin

| | |
|---|---|
| Crates | `vh-product-admin`, `vh-product-admin-sdk` (gear `product-admin`) |
| Contract | `ProductAdminApi`: `list_resource_types`, `search_resources`, `get_resource`, `update_resource` (reason of 10–500 characters checked before any call), `get_platform_overview`, `list_audit`; `AdminResourcesV1` (`describe`, `list`, `get`, `update`) in the SDK, implemented by every gear |
| REST (`/cf/product-admin/v1`) | `GET /resources`, `GET /resources/{type_id}?q=`, `GET/PATCH /resources/{type_id}/{id}`, `GET /overview`, `GET /audit` |
| GTS types owned | `gts.vh.votehub.admin.registry.v1~`, `gts.vh.votehub.admin.overview.v1~`, `gts.vh.votehub.admin.audit_record.v1~`, `gts.vh.votehub.audit.record.v1~` (tenant audit); provider plugin type `gts.cf.toolkit.plugins.plugin.v1~vh.votehub.admin.resource_provider.v1~` (file in the SDK) |
| PEP | registry `describe`; the requested admin type `list`, `get`, `update` (a type outside `gts.vh.votehub.admin.*` is `400` before the PDP); overview `get`; audit record `list` |
| Behaviour | the overview adds up what the gears and Account Management report; an edit is recorded as `pending` before it is sent, and settled with the answer ([product-administration.md](product-administration.md#34-audit)) |
| Tables | `vh_product_admin_audit` |

### 2.9 Access

| | |
|---|---|
| Crates | `vh-access`, `vh-access-sdk` (gear `access`), added in phase 6 as the interim PDP (ADR-0004) |
| Contract | `AccessApi`: the caller's access, role assignments of a tenant; internal `list_role_holders` (Election Manager); also an AuthZ Resolver plugin ([authorization.md](authorization.md#6-interim-state-vs-target)) |
| REST (`/cf/access/v1`) | `GET /me`, `GET/POST /role-assignments`, `DELETE /role-assignments/{id}`; internal `GET /role-holders` |
| GTS types owned | `gts.vh.votehub.access.role_assignment.v1~`; publishes VoteHub's tenant types for Account Management |
| Tables | `vh_access_role_assignments` |

### 2.10 Phase 5 checks

* Per gear: unit tests that every method asks the PDP for the documented resource type
  and action, that a refusal is `403`, that every schema file is listed, and that the
  documents are admitted and valid against their types.
* `testing/e2e/smoke.py`: every VoteHub API publishes paths, Onboarding's config answers anonymously; the modules next to it check
  each gear through it.
* `testing/e2e/events.py`: the events of an election are stored by the Event Broker and none
  ends in the dead letters of the outbox.
* `make gears-sync`, `make gts-check`, `make openapi-check`.

## 3. Open points

* Resource Group's base type is `gts.cf.core.rg.group.v1~` on crates.io and on gears-rust
  `main`; earlier VoteHub documents said `v2` (corrected).
* `AdminResourcesV1` is an in-process trait for now; it needs a toolkit-contract
  projection (gRPC) when a gear runs out of process (PG-11).
* RBAC role definitions that grant the published permissions (PG-02).
* [PLATFORM-GAPS.md](../PLATFORM-GAPS.md), and DESIGN §17 #1, #2, #5, #6, #7, #8.
