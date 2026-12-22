---
status: proposed
date: 2026-12-21
---

# ADR-0018: Self-service sign-up, email confirmation, password reset and social login on Keycloak and Account Management

**ID**: `vh-adr-self-service-sign-up-on-keycloak-and-am`

## Context and Problem Statement

VoteHub must allow self-registration with email and confirmation, forgot password, and
social login (GitHub, Google) through Keycloak, as well as invitations (PRD
VH-AUTH-001…006). Account Management provisions users only through its API (invite
model) and binds every user to a tenant; it does not support self-registration. How do
we offer self-service without bypassing AM?

## Decision Drivers

* Every user must exist in AM with a tenant, so tenancy, RBAC and isolation hold.
* Use Keycloak for everything it already does well: login, email verification, password
  reset, brute-force protection, identity brokering.
* Keep VoteHub-specific IdP code small and replaceable by a future AM capability.

## Considered Options

1. **VoteHub Onboarding gear** with public sign-up routes that create the tenant and user
   **through AM** (service account), Keycloak handling verification, reset and social
   brokering; Keycloak's own registration form off.
2. Keycloak registration form on, with a post-registration hook/event listener that
   creates the AM tenant.
3. No self-registration (invite only, AM's default) — rejected by the product
   requirements.

## Decision Outcome

Chosen option 1 (flows in DESIGN §6.5).

* `POST /cf/onboarding/v1/signups`: rate-limited; AM creates tenant (type
  `organization`) and provisions the user with required action *Verify Email*; RBAC
  grants `tenant_admin`, `election_manager`, `voter`; Licensing provisions the account on
  Show of Hands. Compensation deletes the tenant on failure.
* Email confirmation and forgot password: Keycloak realm features; SMTP to Mailpit on the
  desktop.
* Social login: Keycloak identity providers for GitHub and Google. First broker login
  links to an existing user only by verified email; otherwise it hands a signed,
  short-lived token to `/signup/social`, where Onboarding provisions tenant + user via AM
  and links the brokered identity.
* The two operations outside AM's IdP contract (create a user with a verified email and
  no password; link a brokered identity) sit behind `SelfSignupIdpV1`, implemented for
  Keycloak with an admin service-account secret kept in **CredStore**. They are proposed
  upstream as AM / Keycloak-plugin features.
* `allow_self_registration` and per-provider switches are configuration.

*Phase-6 note*, where the build differs from the text above:

* First broker login may create the Keycloak user. That user has no `tenant_id`, so the API
  refuses their token; the SPA opens `/sign-up/organization`, and
  `POST /signups/social` creates the organization and binds the user to it. This needs no
  hand-over token and no Keycloak extension.
* Onboarding's Keycloak client secret comes from the environment, not from CredStore,
  whose Vault / OpenBao plugin is not published (PG-09).
* Onboarding also sends invitations, because Account Management has no invitation email.
* Onboarding links a GitHub account to a user it invites from a GitHub organization
  (VH-AUTH-010), again behind `SelfSignupIdpV1`.

### Consequences

* Good: self-service UX with AM still the system of record; Keycloak does the
  security-sensitive flows.
* Bad: Onboarding holds a Keycloak admin credential (scoped service account, secret in
  CredStore, rotated); it is the only VoteHub gear with that power and has no other
  routes.
* Bad: option 2 would need Keycloak extensions (Java SPI) and split the logic across
  systems; rejected.

### Confirmation

E2E (desktop): sign up → confirmation email in Mailpit → cannot sign in before
confirming → confirm → signed in as tenant admin of the new organization; forgot
password resets; a mocked OIDC provider stands in for GitHub/Google in CI to test link
and new-user paths.

## Traceability

PRD §6.1 VH-AUTH-*; DESIGN §6.2, §6.5, §17 (5). Amends ADR-0002.
