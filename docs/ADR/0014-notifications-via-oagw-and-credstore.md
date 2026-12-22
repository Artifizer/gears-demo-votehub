---
status: proposed
date: 2026-12-21
---

# ADR-0014: Notifications and webhooks through OAGW with CredStore credentials

**ID**: `vh-adr-notifications-via-oagw-and-credstore`

## Context and Problem Statement

The issue: send published results to the bundled receiver using tenant-specific
credentials, rotate them without changing configuration, and enforce per-tenant outbound
limits; invitations and reminders are delivered too.

## Decision Drivers

* Credentials never in VoteHub config or database.
* Outbound calls observable and rate-limited per tenant.
* Works offline (bundled receiver).

## Considered Options

1. **Notification Manager → OAGW, credential reference resolved by OAGW from CredStore.**
2. Notification Manager calls receivers directly with secrets it stores.

## Decision Outcome

Chosen option 1. A webhook endpoint stores only `credential_ref`; OAGW resolves it in
CredStore (OpenBao/Vault backend) under the tenant's scope, signs/authenticates the call
and applies per-tenant limits. Deliveries are retried with backoff and recorded for
auditors. Emails in the demo go to the bundled mail receiver (Keycloak's own emails too).

*Phase-7 note:* OAGW cannot be linked next to License Enforcement (PG-01), so Notification
Manager sends the requests itself behind a port, with the secret from CredStore, a signature,
retries and a limit per organization. The decision stands; OAGW replaces that port.

### Consequences

* Good: demonstrates CredStore rotation and OAGW limits live.
* Bad: one more hop on outbound calls — irrelevant at demo volume.

### Confirmation

E2E: rotate a tenant's credential in CredStore, release results, the receiver sees the
new credential; exceeding the per-tenant limit defers deliveries.

## Traceability

#6713 "Recovery and integrations", gears rows CredStore, OAGW; DESIGN §8.4.
