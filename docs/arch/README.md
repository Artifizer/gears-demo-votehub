# Architecture guides

How VoteHub is built on Gears Platform 1.0, one topic per guide. The guides expand
[DESIGN.md](../DESIGN.md) for the people who implement phases 4–8 of
[PLAN.md](../PLAN.md); requirements are in [PRD.md](../PRD.md) and decisions in
[ADR/](../ADR/README.md). Where a guide and DESIGN disagree, DESIGN wins until the guide's
change is reflected there.

| Guide | Covers | Design |
|-------|--------|--------|
| [multi-tenancy.md](multi-tenancy.md) | tenant tree, tenant types and modes, barriers, Tenant Resolver, account = top-level tenant | DESIGN §6.1 |
| [users-and-groups.md](users-and-groups.md) | AM users, self-registration, invitations, Resource Group groups, sending elections to groups, eligibility snapshot | DESIGN §6.5, §6.6 |
| [authentication.md](authentication.md) | Keycloak realm, OIDC code + PKCE, OIDC AuthN plugin, SecurityContext, acting in a sub-tenant | DESIGN §6.2, §6.5 |
| [authorization.md](authorization.md) | RBAC roles, inheritance, collection scope, PEP per endpoint, policy table, interim PDP | DESIGN §6.3 |
| [licensing.md](licensing.md) | tiers, metrics and features, catalog, License / Quota Enforcement projection, plan changes | DESIGN §10 |
| [product-administration.md](product-administration.md) | root tenant, product roles, admin-resource contract, audit, what is never visible | DESIGN §6.4 |
| [events-and-live-updates.md](events-and-live-updates.md) | topics and event types (GTS), outbox, consumer groups, browser SSE, coalescing, fallback relay | DESIGN §8.5, §11 |
| [secret-ballots.md](secret-ballots.md) | separation guarantee, flows, residual risk, leak tests | DESIGN §9 |
| [gears.md](gears.md) | platform gears used (crates, versions, gaps) and VoteHub gear contracts (phase 5 plan) | DESIGN §4, §5 |

All guides are drafts written in phase 3; each states what is true in phase 0 and what
changes when the corresponding phase lands.
