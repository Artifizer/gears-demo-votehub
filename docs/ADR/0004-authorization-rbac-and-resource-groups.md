---
status: proposed
date: 2026-12-21
---

# ADR-0004: Authorization with RBAC roles and Resource Group scopes

**ID**: `vh-adr-authorization-rbac-and-resource-groups`

## Context and Problem Statement

The issue defines scoped roles — tenant administrators, election managers, voters,
observers, auditors — with inheritance across departments, managers restricted to
selected election collections, and "an administrative role alone grants no vote".

## Decision Drivers

* #5448 C2: every VoteHub operation is a PEP call through authz-resolver.
* Platform RBAC (gears-rust#4320, #6334, #6337, #6338) and AM-owned groups (#6331,
  #6375) are the 1.0 answer for roles and groups, but are still being delivered.
* Eligibility to vote is a property of the election (frozen snapshot), not only a role.

## Considered Options

1. **Platform RBAC** for roles at tenant scope + **Resource Group** for user groups
   (eligibility) and election collections (manager scope); eligibility snapshot checked
   by Ballot Box.
2. A VoteHub-specific PDP plugin with its own role tables.

## Decision Outcome

Chosen option 1.

* Built-in roles in RBAC configuration: `tenant_admin`, `election_manager`, `voter`,
  `observer`, `auditor`; at root: `product_admin`, `product_support`. Assigned to users
  or groups at a tenant; inherited by sub-tenants.
* Election collections are Resource Group groups of elections; a manager's assignment
  can be scoped to collections, which the PDP returns as group constraints.
* Casting needs `gts.vh.votehub.ballot_box.ballot.v1~:cast` **and** snapshot membership — two independent
  checks, so `tenant_admin` without `voter` and snapshot membership cannot vote.

**Interim** (until RBAC and AM groups are released): run the platform `static-authz-plugin`
/ `tr-authz-plugin` with a VoteHub policy file that maps the same roles from IdP group
claims, behind the same PEP calls. Switching to RBAC changes configuration only.

*Phase-3 note:* neither `static-authz-plugin` (config: vendor, priority, batch,
denied subjects) nor `tr-authz-plugin` (tenant hierarchy and group predicates) has roles
or a policy file, so they give tenant isolation but not the role matrix. The interim
therefore needs a small VoteHub authz plugin with a role table from configuration,
implementing the same plugin contract and retired when RBAC lands; this is narrower than
option 2 (no own role tables in a database) and is tracked as DESIGN §17 item 1.

*Phase-6 note:* the interim PDP is the Access gear (`gears/access`). It differs from the
phase-3 note in one point: assignments are rows, not configuration, because tenant admins
assign roles in Vote Admin and sign-up assigns them to new organizations. Only the product
roles and Onboarding's identity stay in configuration. Role screens are therefore live.

*Phase-7 note:* an `election_manager` assignment may name a collection. The PDP then answers
with a constraint on the property `collection_id`, which the gears map to a column.

### Consequences

* Good: identical PEP code before and after RBAC lands; the demo shows real platform
  RBAC once available.
* Bad: until RBAC ships, VoteHub maintains a role table and a decision point of its own,
  and existing assignments must be moved when it does.

### Confirmation

PEP calls exist on every endpoint (lint + review); e2e matrix role × action; the
"admin cannot vote" test.

## Traceability

#6713 "Scoped roles", "Registered voters only"; gears rows RBAC, Resource Group, AuthZ
Resolver; DESIGN §6.3.
