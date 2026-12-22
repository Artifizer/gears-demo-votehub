# Architecture Decision Records

VoteHub's decisions, in [MADR](https://adr.github.io/madr/) form. VoteHub is the demo
application for [gears-rust#6713](https://github.com/constructorfabric/gears-rust/issues/6713)
(Gears Platform 1.0). New ADRs take the next number; superseded ones stay, marked
`superseded by NNNN`.

| ADR | Title | Status |
|-----|-------|--------|
| [0001](0001-platform-1-0-reference-demo.md) | Build VoteHub as the Gears Platform 1.0 reference demo | proposed |
| [0002](0002-identity-and-tenancy-on-account-management.md) | Identity and tenancy on Account Management, Keycloak and OIDC | proposed |
| [0003](0003-product-administration-from-root-tenant.md) | Product administration from the root tenant | proposed |
| [0004](0004-authorization-rbac-and-resource-groups.md) | Authorization with RBAC roles and Resource Group scopes | proposed |
| [0005](0005-gear-decomposition.md) | Election Manager, Ballot Box, Results Engine, Notification Manager | proposed |
| [0006](0006-secret-ballots.md) | Secret ballots by separating participation from choices | proposed |
| [0007](0007-licensing-on-platform-gears.md) | Licensing tiers on platform License and Quota Enforcement | proposed |
| [0008](0008-postgresql-first.md) | PostgreSQL first | proposed |
| [0009](0009-single-spa-four-panels.md) | One SPA with four role-gated panels (shadcn/ui, Tailwind) | proposed |
| [0010](0010-contract-first-apis-and-mock-ui.md) | Contract-first APIs; the mock UI runs on the same contracts | proposed |
| [0011](0011-results-exactly-once-and-reconciliation.md) | Results: exactly-once processing, reconciliation, controlled release | proposed |
| [0012](0012-events-and-transactional-outbox.md) | Domain events through Event Broker with a transactional outbox | proposed |
| [0013](0013-voting-methods-as-plugins.md) | Voting methods as in-process plugins in Types Registry | proposed |
| [0014](0014-notifications-via-oagw-and-credstore.md) | Notifications and webhooks through OAGW with CredStore | proposed |
| [0015](0015-deployment-profiles.md) | Desktop and Kubernetes deployment from one codebase | proposed |
| [0016](0016-live-dashboards-via-event-broker.md) | Live dashboards through Event Broker SSE, with GTS-registered topics | proposed |
| [0017](0017-groups-on-resource-group.md) | User groups, election audiences and collections on Resource Group | proposed |
| [0018](0018-self-service-sign-up-on-keycloak-and-am.md) | Self-service sign-up, email confirmation, password reset and social login | proposed |
| [0019](0019-elections-polls-and-surveys-one-model.md) | Elections, polls and surveys are one model with a kind | proposed |
| [0020](0020-production-frontend-from-the-mock-ui.md) | The production frontend grows out of the mock UI | proposed |
