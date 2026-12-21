---
status: proposed
date: 2026-12-21
---

# ADR-0010: Contract-first APIs; the mock UI runs on the same contracts

**ID**: `vh-adr-contract-first-apis-and-mock-ui`

## Context and Problem Statement

The plan builds a clickable mock UI before the voting gears exist, while sign-in,
tenants, users and groups are real from the start. How do we keep the mock honest and
the switch to live cheap?

## Decision Drivers

* #5448 C3: gears expose toolkit-contract `Api` contracts with a REST projection.
* The mock must not drift from the real API.
* Screens move from mock to live one gear at a time.

## Considered Options

1. **Contracts first**: write each gear's SDK contract and REST projection (stubs
   returning `501`) first; generate OpenAPI; the SPA's typed client and MSW handlers are
   generated/typed from it; per-gear `mock|live` switch.
2. Hand-written mock API (JSON server) designed separately.
3. Build the gears first, UI afterwards.

## Decision Outcome

Chosen option 1. A contract change regenerates `schema.d.ts`, so stale mocks fail type
checking. Mock-backed screens show a `MOCK` badge; an e2e test asserts it. Platform APIs
(AM, Resource Group, RBAC, Keycloak) are always live.

### Consequences

* Good: the demo can be shown early; switching a gear to live is a config flag.
* Bad: contracts are designed before implementation and may need revision; acceptable,
  since they are versioned (`v1`) and unreleased.

## Traceability

PLAN phases 5–7; DESIGN §12–13.
