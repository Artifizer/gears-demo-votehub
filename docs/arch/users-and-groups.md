# Users and groups

| | |
|---|---|
| Status | Draft (phase 3) |
| Design | [DESIGN §5](../DESIGN.md#5-votehub-gears), [§6.1](../DESIGN.md#61-tenant-tree), [§6.5](../DESIGN.md#65-self-registration-email-confirmation-forgot-password-social-login), [§6.6](../DESIGN.md#66-groups-and-sending-elections-to-groups), [§7.1](../DESIGN.md#71-election-manager-vh_elections); [ADR-0002](../ADR/0002-identity-and-tenancy-on-account-management.md), [ADR-0004](../ADR/0004-authorization-rbac-and-resource-groups.md), [ADR-0017](../ADR/0017-groups-on-resource-group.md), [ADR-0018](../ADR/0018-self-service-sign-up-on-keycloak-and-am.md) |
| Requirements | VH-AUTH-001, VH-AUTH-002, VH-AUTH-004, VH-AUTH-005, VH-ORG-008, VH-GRP-001…005, VH-AUD-006, VH-AUD-007, VH-AUD-010, VH-AUD-011, VH-AUD-012, VH-COL-001, VH-COL-002, VH-ROLE-001 |

## Purpose and scope

Where VoteHub's people and groups live and how they are used: Account Management (AM)
users, the two ways in (self-registration through `vh-onboarding`, invitation by a tenant
admin), user groups in Resource Group (RG), sending elections to groups, the eligibility
snapshot, roles on groups and election collections. The tenant tree is in
[multi-tenancy.md](multi-tenancy.md); Keycloak flows are in
[authentication.md](authentication.md).

VoteHub stores **no user or group tables**. Users are AM's (Keycloak is their source of
truth behind AM's IdP contract); groups and memberships are RG's. VoteHub stores only ids:
`eligible_groups.group_id`, `eligibility_snapshot.user_id`, `elections.collection_group_id`.

## Model

| Concept | Owner | Identifier / type | Notes |
|---------|-------|-------------------|-------|
| User | AM, through the Keycloak IdP plugin | `gts.cf.core.am.user.v1~`; id = Keycloak user id | belongs to **one** tenant (VH-ORG-008) |
| User group | RG, AM's type | `gts.cf.core.rg.group.v1~cf.core.am.user_group.v1~` | tenant-scoped, nestable, members are users |
| Election collection | RG, VoteHub's type | `gts.cf.core.rg.group.v1~vh.votehub.elections.collection.v1~` | members are `gts.vh.votehub.elections.election.v1~` |
| Role assignment | RBAC (interim PDP until it ships) | role × (user or group) × tenant [× collection] | inherited by managed sub-tenants |
| Eligibility snapshot | `vh-elections` (`vh_elections.eligibility_snapshot`) | (election_id, user_id), unique | frozen at opening; turnout denominator |

How a user is bound to a tenant in Keycloak (gears-rust
`gears/system/account-management/plugins/keycloak-idp-plugin/docs/DESIGN.md`): on
provisioning, the plugin sets the immutable `tenant_id` and `user_type = "user"` user
attributes, joins the user to the tenant group `/tenants/<tenant id>`, and applies the
configured required actions (default `VERIFY_EMAIL`; `emailVerified` is derived as its
complement). The realm's `tenant_id` mapper puts the attribute into tokens, which is how
the gateway learns the subject tenant ([authentication.md](authentication.md)).

A person in two universities needs two accounts (ADR-0002). Access to other units of the
same university comes from role assignments at a faculty and from group membership, not
from moving the user.

## How it works

### Self-registration (`vh-onboarding`)

`POST /cf/onboarding/v1/signups` is a public, rate-limited route. Onboarding calls AM with
its own service identity, so AM remains the only writer of tenants
and users (ADR-0018):

1. `AccountManagementClient::create_tenant` with parent = root, type `organization`,
   `self_managed: true` ([multi-tenancy.md](multi-tenancy.md#tenant-types)).
2. `AccountManagementClient::create_user(tenant_id, IdpNewUser { username, email,
   first_name, last_name, password })`. The plugin's default required action
   `VERIFY_EMAIL` blocks token issuance until the email is confirmed.
3. Role assignments `tenant_admin`, `election_manager`, `voter` at the new tenant
   (VH-AUTH-001).
4. `vh-licensing` provisions the account on *Show of Hands*.
5. `202`; Onboarding asks Keycloak for the verification email (Mailpit on the desktop).
   If Keycloak refuses, the sign-up is undone and fails.

Any failure after step 1 deletes the tenant (compensation); no state is kept
between attempts, so a failed sign-up is simply repeated. A sign-up or invitation runs to
its end even when the browser goes away, so its undo steps always run. In the social
variant AM's Keycloak plugin binds the existing user to the tenant; Onboarding adds them to
the tenant's Keycloak group, which AM's user list reads, and on a failure removes the
binding again, or the user could never sign up. `allow_self_registration: false` disables the route. The social-login variant
(first social sign-in → `/sign-up/organization`) needs two operations that AM's IdP
contract does not have — create a user with a verified email and no password, and link a
brokered identity — and sits behind `SelfSignupIdpV1` (DESIGN §6.5, DESIGN §17 item 5).

### Invitation

```mermaid
sequenceDiagram
    participant A as Tenant admin (Vote Admin panel)
    participant O as vh-onboarding
    participant AM as Account Management
    participant KC as Keycloak (via IdP plugin)
    participant U as Invitee
    A->>O: POST /cf/onboarding/v1/invitations {tenant_id, email, names, roles}
    O->>AM: create user in the tenant
    AM->>KC: create user, tenant_id attribute, tenant group
    O->>O: assign roles (Access)
    O->>KC: execute-actions-email (verify email, set password)
    KC-->>U: mail with the link
    U->>KC: set password, sign in (or GitHub/Google with the invited email)
```

The invitee joins the inviting tenant (VH-AUTH-005). Accepting through social login links
the provider identity only to a user with the same verified email.

### Import from GitHub

Vote Admin → Users → *Import from GitHub* invites members of a GitHub organization or team
(VH-AUTH-010, DESIGN §6.5):

```mermaid
sequenceDiagram
    participant A as Tenant admin (Vote Admin panel)
    participant O as vh-onboarding
    participant GH as GitHub GraphQL API
    participant KC as Keycloak
    A->>O: POST /github-imports {tenant_id, organization, team?, token}
    O->>GH: members with names and emails, 100 per page
    O->>KC: who is linked to a user already
    O-->>A: members, each "uninvited" or "member"
    A->>O: POST /github-imports/{id}/invitations {people, roles}
    loop each person
        O->>O: invite, as above
        O->>KC: link the GitHub account (email as GitHub shows it)
    end
    O-->>A: invited, already registered or failed, per person
```

* The token needs the scopes `read:org`, `read:user` and `user:email`. It is kept neither in
  memory after the request, nor in a table, nor in a log.
* The member list lives in the memory of the one server process for 30 minutes. After a
  restart the second call answers `404` and the admin loads the list again.
* The link is best effort: without it the person still has the mail with the set-password
  link.
* Limits: somebody who signed in with GitHub before and has no organization counts as
  registered and cannot be invited; somebody invited at an email that was typed in is not
  recognised by later imports.

### User groups

Tenant admins manage groups in Vote Admin → Groups directly on the RG API
(`/cf/resource-group/v1/groups`, `/cf/resource-group/v1/memberships`; SDK trait
`ResourceGroupClient`, an alias of `ResourceGroupApi`): create, rename, delete, nest, add
and remove members (VH-GRP-001). RG enforces the forest invariants (single parent, no
cycles: `CycleDetected`) and tenant scoping; AM publishes the user-group and membership
schemas at startup and asks RG to delete a tenant's groups when the tenant is hard-deleted.
Before adding a member, the UI checks the user exists in the tenant with
`GET /cf/account-management/v1/tenants/{tenant_id}/users?user_id=<id>`.

### Sending an election to groups and freezing eligibility

```mermaid
sequenceDiagram
    participant M as Election manager
    participant E as vh-elections
    participant RG as Resource Group
    participant Z as authz-resolver (PDP)
    participant EB as Event Broker
    M->>E: set eligible groups {group_id, include_subgroups}
    E->>RG: resolve members (preview count, VH-AUD-010)
    Note over E: open (time or manager)
    E->>RG: get_group_descendants (if include_subgroups) + list_memberships, paged
    E->>Z: keep users holding voter in the election's tenant
    E->>E: write eligibility_snapshot once (unique election_id, user_id)
    E->>EB: elections.opened {eligible_count}
    E->>EB: one elections.invited per eligible user (subject_owner = user)
```

* Groups must belong to the election's tenant or a tenant in its subtree (VH-AUD-012).
* Membership is resolved in pages inside the opening job, not in a request (ADR-0017).
* The event per voter is
  `gts.cf.core.events.event.v1~vh.votehub.elections.invited.v1~`; `vh-notifications`
  emails the voter and the voter's SPA shows the election live (VH-GRP-003).
* Later group or role changes do not touch the snapshot (VH-AUD-007): turnout keeps a
  stable denominator.
* Ballot Box checks **both** the `cast` permission on
  `gts.vh.votehub.ballot_box.ballot.v1~` and snapshot membership, so an admin role alone
  never grants a vote (VH-ROLE-001). Users outside the snapshot see "not eligible"; users
  of other tenants get `404` (VH-AUD-011).

### Roles on groups

A role can be assigned to a group at a tenant, e.g. *Engineering students* get `voter` in
the Faculty of Engineering (VH-GRP-004). RBAC binds roles to RG groups (ADR-0004); until
RBAC and AM-owned groups ship (gears-rust#4320, #6334, #6331), the Access gear stores the
assignment and applies it to the members of the group and of its subgroups
([authorization.md](authorization.md#6-interim-state-vs-target)).

Resource Group keeps every member of a group inside the group's tenant, so a university
group cannot hold a faculty's user; the demo data places groups accordingly.

### Election collections

Every election belongs to exactly one collection chosen at creation (VH-COL-002). Tenant
admins create collections (*Student council*, *Faculty board*) and assign
`election_manager` per collection (VH-COL-001). Election Manager registers the collection
type in Types Registry and makes each election a member of its collection; an election without a choice goes to *General*, created on demand.
The PDP returns the manager's collections as constraints on `collection_id`, which the
secure ORM applies to the elections and their results. A
collection is deleted only when it holds no election.

## Configuration

Keycloak IdP plugin and Onboarding (`config/docker.yaml`):

```yaml
keycloak-idp-plugin:
  config:
    vendor: "constructorfabric"
    priority: 10
    security_context:
      platform_tenant_id: "00000000-df51-5b42-9538-d2b56b7ee953"
    keycloak:
      base_url: "http://keycloak:8076/"
      bootstrap_admin: { client_secret: "${VOTEHUB_KEYCLOAK_BOOTSTRAP_SECRET}" }
      realm_admin: { default_shared_realm_secret: "${VOTEHUB_KEYCLOAK_REALM_ADMIN_SECRET}" }
    tenant_facade: { tenant_group_root: "/tenants" }
    user_facade: { default_user_required_actions: ["VERIFY_EMAIL"] }
onboarding:
  config:
    demo_data: "/etc/votehub/demo-world.json"   # DEMO_DATA; empty in prod
    keycloak:
      client_id: "votehub-onboarding"          # may manage users only
      client_secret: "${VOTEHUB_KEYCLOAK_ONBOARDING_SECRET}"
      web_url: "${VOTEHUB_WEB_URL}"            # where the links in mails lead
```

`allow_self_registration`, `social_providers` and the sign-up limits are Onboarding
settings too. Without the `keycloak` section (`dev`, `e2e`) no mail is sent, social
sign-up is off and an import links no GitHub accounts. `github_api_url` points the import to
another GitHub, for example GitHub Enterprise Server.

Election collection type, registered by `vh-elections`:
`gts.cf.core.rg.group.v1~vh.votehub.elections.collection.v1~` with a membership schema that
admits `gts.vh.votehub.elections.election.v1~`.

## Current state

| Aspect | Now | Later |
|--------|-----|-------|
| Users | created through AM: demo data, sign-up, invitation, import from GitHub | same |
| Groups | Resource Group, managed in Vote Admin | AM-owned groups (PG-04) |
| Roles | Access gear (interim PDP) | RBAC |
| Eligibility | live: Election Manager freezes the members who hold `voter` at opening | same |
| Election collections | Vote Admin → Collections; managers of one, several or all collections | assignments in RBAC |

## Testing

* E2E (ADR-0017): a group member is eligible, a non-member is not, a user added after
  opening is not; assigning `voter` to a group grants it to all members.
* E2E (ADR-0018, desktop): sign up → mail in Mailpit → cannot sign in before confirming →
  confirm → tenant admin of the new organization; a mocked OIDC provider covers the social
  link and new-user paths in CI.
* E2E (VH-AUTH-010): `testing/e2e/identity.py` and `apps/web-mock/e2e/local/github-import.spec.ts`
  import from a stand-in for GitHub: a refused token, who is known, invitations, permissions.
* E2E: "admin role alone cannot vote"; invitation joins the inviting tenant; a university
  manager targets a faculty group, a faculty manager cannot target a university group.
* DB behaviour: `eligibility_snapshot` uniqueness and the one-time write under concurrent
  open attempts (`cf-gears-test-containers`).
* Load: opening a 10,000-member election (paged resolution).

## Open points

* DESIGN §17 (1): RBAC and AM-owned groups timing (interim PDP, ADR-0004).
* DESIGN §17 (5): self-service onboarding outside AM's IdP contract (`SelfSignupIdpV1`).
* The snapshot stores `user_id`; it is the JWT `sub`,
  `SecurityContext.subject_id` and the user id of RG memberships: all three are the
  Keycloak user id (seen working in phase 6).
