---
status: proposed
date: 2026-12-21
---

# ADR-0001: Build VoteHub as the Gears Platform 1.0 reference demo

**ID**: `vh-adr-platform-1-0-reference-demo`

## Context and Problem Statement

[gears-rust#6713](https://github.com/constructorfabric/gears-rust/issues/6713) asks for a
demo application (scenario, backend, user interface, admin panel) for
[Platform 1.0](https://github.com/constructorfabric/gears-rust/issues/5448). VoteHub is
that demo. It must also be a credible product (tiers, four panels). How far should it
lean on platform gears versus building its own components?

## Decision Drivers

* The demo exists to prove the 1.0 promise: "deploy the platform, connect your service
  and IdP, manage access, publish/consume events, register types, call external APIs
  with stored credentials, survive a replica failure".
* Every platform gap the demo hits is valuable feedback before 1.0.
* VoteHub's own gears should be examples of the 1.0 gear criteria (C2, C3, C4, C7, C8a).

## Considered Options

1. **Platform first**: use every Platform 1.0 gear that covers a need; custom gears only
   for the voting domain.
2. **Self-contained product**: own identity, tenancy and licensing; platform used only
   for the toolkit and resolvers.

## Decision Outcome

Chosen option 1. VoteHub uses Flight Control, API Gateway, Service Discovery, gRPC Hub,
Types Registry, AuthN Resolver + OIDC plugin, Account Management, Tenant Resolver, AuthZ
Resolver + RBAC, Resource Group, Event Broker, Cluster, CredStore, OAGW and the
License/Quota gears. Custom gears: Election Manager, Ballot Box, Results Engine,
Notification Manager, voting-method plugins, Licensing (catalog), Product Admin.

### Consequences

* Good: the demo exercises exactly what 1.0 ships; adopters can copy its patterns.
* Good: less product code to own (no identity, no event store, no credential store).
* Bad: VoteHub depends on gears still converging for 1.0 (RBAC, AM groups); see
  ADR-0004. Timelines couple.
* Bad: product features the platform does not offer (self-registration, one user in
  many organizations) are out of scope.

### Confirmation

`Gears.toml` lists the platform gears with pinned versions; the e2e suite runs the
issue's scenario; a gap found in a platform gear becomes a gears-rust issue linked from
`docs/PLAN.md`.

## Traceability

#6713 (all items), #5448 "What an adopting team can do", DESIGN §3–5.
