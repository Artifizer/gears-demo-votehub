---
status: proposed
date: 2026-12-21
---

# ADR-0015: Desktop (embedded) and Kubernetes (distributed) deployment from one codebase

**ID**: `vh-adr-deployment-profiles`

## Context and Problem Statement

The issue: run the same web app on a desktop or in Kubernetes with Helm; the desktop
launcher starts PostgreSQL, a local IdP and secret store, and a bundled HTTP receiver; no
internet after setup; in the cloud, application gears run as separate services using the
same ToolKit contracts.

## Decision Drivers

* #5448 C3 (in-process or OoP by configuration) and C4 (image + Helm chart per gear).
* Presenters need a one-command start.

## Considered Options

1. **Two profiles from one codebase**: embedded `votehub-server` for desktop; Flight
   Control + one pod per gear for Kubernetes.
2. Kubernetes only (kind on laptops).

## Decision Outcome

Chosen option 1, following gears-rust's deployment profiles (toolkit-oop ADR-0001):

* **Desktop**: `make prod` (Docker Compose; `make demo-accounts` adds demo users, and
  `make demo-switch` replaces Keycloak with
  a switch between the demo users): Postgres, Keycloak (realm import + seed),
  OpenBao, Mailpit + HTTP receiver, `votehub-server` (all gears in-process), web (nginx).
* **Kubernetes**: umbrella Helm chart `votehub` → platform charts (Flight Control, IAM,
  Event Broker, CredStore, OAGW) + one chart per VoteHub gear; gears register with Flight
  Control's directory and talk over gRPC (`toolkit_transport_grpc`). Cluster provides
  leader election for schedulers.
* Event Broker runs in its standalone topology on the desktop and in its cluster
  topology (≥ 2 ingest, ≥ 2 delivery) on Kubernetes; Keycloak is a container with a realm
  import on the desktop and a Helm release (or the customer's Keycloak) in the cloud.
* A seed job creates the demo universities through public APIs in both profiles.
* Both shapes pass the same scenario e2e (PRD VH-DEP-003).

### State (2026-12-22)

The chart in `deploy/helm/votehub` runs `votehub-server` with all gears as one pod, and the
scenario e2e passes on it. One pod per gear needs remote clients for Account Management,
Resource Group, CredStore, Tenant Resolver and OAGW, which are not published
([PG-11](../PLATFORM-GAPS.md#pg-11)). The gears' contracts are ready for it; the charts per
gear, Flight Control and the replicas follow when those clients exist.

### Consequences

* Good: same contracts and code in both; failover demo possible in Kubernetes.
* Bad: two packaging paths to maintain; CI runs the e2e suite on both (desktop on every
  PR, kind nightly).

## Traceability

#6713 "Local and cloud operation"; #5448 C3, C4; DESIGN §2.2, §14.
