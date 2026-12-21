---
status: proposed
date: 2026-12-21
---

# ADR-0002: Identity and tenancy on Account Management, Keycloak and OIDC

**ID**: `vh-adr-identity-and-tenancy-on-account-management`

## Context and Problem Statement

VoteHub needs users, organizations (universities) with departments (faculties), sign-in
and invitations. The first draft of the PRD assumed a product-owned identity gear with
self-registration, personal workspaces and users belonging to many organizations. The
issue's gear table assigns this to Account Management, the OIDC AuthN plugin and Tenant
Resolver.

## Decision Drivers

* #5448 C2: identity, tenants and access decisions come only through the resolvers, so a
  vendor can bring its own IdP and tenant tree.
* The demo must run offline with a local IdP.
* "A user from another university cannot see the election" — strict tenant isolation.

## Considered Options

1. **Account Management + Keycloak IdP plugin + OIDC AuthN plugin + AM-backed Tenant
   Resolver.**
2. **Own identity gear** (passwords, sessions, opaque tokens, organizations, memberships)
   plugged in through AuthN / AuthZ / Tenant Resolver plugins.

## Decision Outcome

Chosen option 1.

* Tenant types: `root` (VoteHub Platform), `organization` (a university = an account),
  `department` (faculty, managed by its parent).
* Users are provisioned through AM into Keycloak and belong to one tenant. Access to
  other units of the same university comes from role assignments at sub-tenants and
  group membership (ADR-0004).
* Joining: invitations by tenant admins (AM provisions the user; Keycloak sends a
  set-password email) **and self-registration**, also provisioned through AM by the
  Onboarding gear — see [ADR-0018](0018-self-service-sign-up-on-keycloak-and-am.md).
  Email confirmation, forgot password and GitHub/Google brokering are Keycloak features.
* The SPA uses OIDC authorization code + PKCE; the gateway validates JWTs through the
  OIDC AuthN plugin.

### Consequences

* Good: no product code for credentials, sessions, MFA, email confirmation, password
  reset or social login (Keycloak).
* Good: the same setup works with a customer's IdP by swapping the IdP plugin.
* Bad: AM is invite-only, so self-service sign-up needs a VoteHub Onboarding gear
  (ADR-0018). No personal workspaces: a self-registered user creates an organization.
* Bad: a person in two universities needs two accounts — acceptable for the demo.

### Confirmation

E2E: sign-in through Keycloak; a Southgate user gets `404` on a Northbridge election;
a faculty admin inherits rights in sub-departments.

## Pros and Cons of the Options

* Option 2 gives a richer consumer product (self sign-up, multi-org users) but
  duplicates platform capabilities and would not demonstrate AM, Keycloak or OIDC.

## Traceability

#6713 "Organizations and groups", gears table rows Account Management, AuthN Resolver,
OIDC AuthN Plugin, Tenant Resolver. DESIGN §6.1–6.2.
