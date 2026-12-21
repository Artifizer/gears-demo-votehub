---
status: proposed
date: 2026-12-21
---

# ADR-0009: One SPA with four role-gated panels, built with shadcn/ui and Tailwind

**ID**: `vh-adr-single-spa-four-panels`

## Context and Problem Statement

The PRD defines four panels (voting, user, tenant admin, system admin); the issue names
three interfaces (user, Vote Admin, Product admin). Separate apps or one?

## Decision Drivers

* One sign-in (Keycloak) and one API client for all roles.
* Presenters switch roles by browser session; a user can hold several roles.
* Fast iteration on a clickable mock.

## Considered Options

1. **One SPA**, areas `/vote/:id`, `/me`, `/admin`, `/product`, gated by roles.
2. Three or four separate SPAs.

## Decision Outcome

Chosen option 1. Stack: React 19, Vite, TypeScript strict, Tailwind CSS, shadcn/ui,
React Router, TanStack Query, React Hook Form + Zod, Recharts (shadcn charts),
`oidc-client-ts`. The product admin area is generated from the admin-resource registry
(ADR-0003). The mock lives in `apps/web-mock`; the production UI (`apps/web`) comes later
and may split the product admin area into its own app.

### Consequences

* Good: shared components, auth, client and design tokens.
* Bad: one bundle ships code for all areas — mitigated with route-level code splitting.
  Guards are cosmetic; the server enforces.

## Traceability

#6713 frontend rows; PRD §5; DESIGN §13.
