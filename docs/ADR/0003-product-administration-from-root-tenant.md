---
status: proposed
date: 2026-12-21
---

# ADR-0003: Product administration from the root tenant

**ID**: `vh-adr-product-administration-from-root-tenant`

## Context and Problem Statement

The issue asks for a *Product admin interface*: "root access for entire product
administration — see/edit all metadata (except secrets), similarly to Django admin
panel". The PRD's system admin panel needs tenant, user and election search, plan and
quota views and charts. Who are these administrators and how do they cross tenant
barriers safely?

## Decision Drivers

* Operators must sign in like everyone else (same IdP), not through a side door.
* Customer tenants are isolated from each other; product admin access must be explicit,
  narrow and audited.
* Secrets and ballot choices are never visible, not even to root.
* Every gear's metadata should appear without writing a bespoke admin page for each.

## Considered Options

1. **Root tenant users with product roles + an admin-resource contract per gear**,
   aggregated by a `vh-product-admin` gear.
2. Direct database access / a generic DB admin tool.
3. Product admins as members of every tenant (role assignment everywhere).

## Decision Outcome

Chosen option 1.

* AM's root tenant ("VoteHub Platform") holds product administrators; the initial
  Platform Administrator is pre-provisioned in the IdP at install, as AM's bootstrap
  defines.
* Roles at the root: `product_admin` (read + edit metadata), `product_support` (read).
* Each VoteHub gear implements `AdminResourcesV1` (toolkit-contract): describe resource
  types (GTS schema, read-only fields), list/search, get, update (through the gear's own
  domain validation). Platform data (tenants, users, groups, roles) comes from the
  platform gears' own APIs under the same role.
* The PDP grants `gts.vh.votehub.admin.*` only to these roles at the root tenant, with a subtree
  constraint that ignores self-managed barriers.
* No admin resource exists for ballot choices or secrets. Every write needs a reason and
  is audited in `vh_product_admin.admin_audit`.

### Consequences

* Good: Django-admin-like UI generated from schemas; new gears appear automatically.
* Good: access stays inside the PEP/PDP model and is auditable.
* Bad: each gear must implement the admin contract (small, templated).

### Confirmation

E2E: a `product_support` user can search Southgate elections but not edit; a
`product_admin` edit is audited; no admin endpoint returns ballot choices or CredStore
values.

## Traceability

#6713 "Product admin interface"; PRD §5.4; DESIGN §6.4.
