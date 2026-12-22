---
status: proposed
date: 2026-12-21
---

# ADR-0017: User groups, election audiences and collections on Resource Group

**ID**: `vh-adr-groups-on-resource-group`

## Context and Problem Statement

Admins need user groups ("Engineering students"), elections must be sent to groups, roles
should be assignable to groups, and election managers are scoped to collections of
elections (PRD VH-GRP-001…005). Where do groups live?

## Decision Drivers

* Platform first: Resource Group provides group forests and memberships, and Account
  Management already registers a user-group type for it
  (`gts.cf.core.rg.group.v1~cf.core.am.user_group.v1~`).
* RBAC binds roles to Resource Group groups.
* Eligibility must be stable once voting opens.

## Considered Options

1. **Resource Group for both** user groups (AM's type) and election collections
   (a VoteHub group type); eligibility snapshot taken at opening.
2. VoteHub-owned group tables.
3. Keycloak groups.

## Decision Outcome

Chosen option 1.

* User groups: AM's user-group type; managed in the Vote Admin panel through the
  Resource Group API; nested groups allowed (cycle detection by Resource Group).
* Election collections: `gts.cf.core.rg.group.v1~vh.votehub.elections.collection.v1~`,
  membership schema admitting `gts.vh.votehub.elections.election.v1~`, registered in Types Registry by
  Election Manager.
* Sending an election to groups stores group ids on the election; at opening Election
  Manager resolves members (transitively if asked), keeps those with the `voter`
  permission in the election's tenant, freezes the snapshot, and emits one
  `elections.invited` event per voter for notifications.

*Phase-7 note:* an election is a member of its collection's group and also carries the
collection id in its own row, because access constraints are applied in the gear's database.

### Consequences

* Good: groups are shared by RBAC, audiences and the admin UI with no VoteHub storage.
* Bad: opening a 10,000-member election resolves membership in one go; done in pages
  inside the opening job, not in a request.

### Confirmation

E2E: a group member is eligible, a non-member is not, a user added after opening is not;
assigning `voter` to a group grants it to all members.

## Traceability

#6713 "Organizations and groups", gears row Resource Group; PRD VH-GRP-*; DESIGN §6.6.
