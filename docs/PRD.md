# VoteHub — Product Requirements

| | |
|---|---|
| Status | Revision 2: body aligned with gears-rust#6713; open questions resolved; awaiting maintainer review |
| Plan | [PLAN.md](PLAN.md) — phase 1 |
| Next | [DESIGN.md](DESIGN.md), [ADR/](ADR/README.md), [arch/](arch/) |
| Built for | [gears-rust#6713 — Demo application for Platform v1.0](https://github.com/constructorfabric/gears-rust/issues/6713) |

Requirement ids have the form `VH-<AREA>-NNN`. Priority: **MVP** (needed for the first
release), **Next** (soon after), **Later** (on the roadmap, not committed). Words like
*must* and *should* follow RFC 2119. Ids are stable: a requirement that is dropped keeps
its id in §15 so that references stay meaningful.

<!-- toc -->

- [0. Scope and the demo scenario](#0-scope-and-the-demo-scenario)
- [1. Vision](#1-vision)
- [2. Personas and roles](#2-personas-and-roles)
- [3. Glossary](#3-glossary)
- [4. Elections](#4-elections)
- [5. Panels](#5-panels)
- [6. Identity, organizations and access](#6-identity-organizations-and-access)
- [7. Groups](#7-groups)
- [8. Live results](#8-live-results)
- [9. Notifications and integrations](#9-notifications-and-integrations)
- [10. Licensing](#10-licensing)
- [11. Non-functional requirements](#11-non-functional-requirements)
- [12. Release scope](#12-release-scope)
- [13. Success metrics](#13-success-metrics)
- [14. Decisions on former open questions](#14-decisions-on-former-open-questions)
- [15. Dropped requirements](#15-dropped-requirements)

<!-- /toc -->

---

## 0. Scope and the demo scenario

VoteHub is the demo application requested in
[gears-rust#6713](https://github.com/constructorfabric/gears-rust/issues/6713) for
[Gears Platform 1.0](https://github.com/constructorfabric/gears-rust/issues/5448): a
multi-tenant service where organizations — universities in the demo — run elections and
polls for their registered people. It is built to show how a product uses the platform:
identity, tenants, roles, groups, events, types, outbound calls, credentials and both
deployment shapes come from platform gears.

**Demo scenario (MVP acceptance, VH-DEMO-001).** A university election manager opens a
faculty council election for the *Engineering students* group. A registered student
votes once; a second submission is rejected; a staff member outside the group cannot
vote; a user from another university cannot see the election. The manager watches
turnout rise live, closes voting, sees that quorum was reached and the totals reconcile,
and releases the results. The Results Engine is stopped and restarted during voting and
catches up without double counting. Released results reach a webhook through OAGW with
tenant credentials from CredStore. A product administrator in the root tenant finds both
universities, their users, elections and plan usage.

| Id | Requirement | Priority |
|----|-------------|----------|
| VH-DEMO-001 | The scenario above runs end to end as an automated test on both deployment shapes (§11.5). | MVP |
| VH-DEMO-002 | Seed data: two universities (Northbridge, Southgate) with faculties, users in every role, groups (*Engineering students*, *Staff*, …) and elections in every state, created through public APIs. | MVP |
| VH-DEMO-003 | A presenter guide lists the script, the role logins and the recovery step. | MVP |

The issue's three interfaces map onto four panels of one web app (§5):

| Panel | Issue interface | Route | Who |
|-------|-----------------|-------|-----|
| Voting panel | User interface | `/vote/:electionId` | eligible voters |
| User panel | User interface | `/me` | everyone signed in |
| Vote Admin panel | Vote Admin interface | `/admin` | tenant admins, election managers, observers, auditors |
| Product Admin panel | Product admin interface | `/product` | product administrators and support in the root tenant |

---

## 1. Vision

VoteHub lets an organization ask its people a question and get a trustworthy answer
fast. An election manager builds an election in minutes, sends it to groups of people,
and watches turnout arrive live. Voters answer in a clean, mobile-friendly flow, vote
exactly once, and can always find what they voted in and, once released, what everyone
decided.

### 1.1 Problem

* Generic form tools do not know who belongs to an organization: they cannot guarantee
  one vote per person, restrict the audience to a group, or show turnout against the
  eligible people.
* Tools that do enforce identity rarely keep choices secret from the organizers.
* Organizations with units (faculties, departments) need one place with separate data
  per unit, administration by inheritance, and isolation from other organizations.
* Results must be trustworthy: counted once, reconciled against the ballots accepted,
  and published only when a responsible person releases them.

### 1.2 Target customers

| Segment | Typical use |
|---------|-------------|
| Universities and schools (demo focus) | student council and faculty board elections, class polls |
| Associations, clubs, unions | member votes, board elections (non-binding) |
| Companies and teams | decisions, pulse polls, secret ballots for sensitive topics |

### 1.3 Goals

1. An election manager opens a first election to a group within 5 minutes of signing in.
2. Every eligible voter has at most one accepted ballot per election, guaranteed by the
   database; secret-ballot choices cannot be tied to a voter through any product
   interface.
3. Each organization's data is isolated from every other organization's.
4. Results are reconciled before release and survive the loss of the results service.
5. Product administrators can find and support any tenant without seeing ballot choices
   or secrets.
6. The product runs on a laptop with one command and on Kubernetes with Helm, from the
   same code.

### 1.4 Non-goals (first release)

* Legally binding or certified elections; end-to-end verifiable cryptographic voting.
* Billing and payment collection (plans switch without payment; §10).
* Per-tenant enterprise SSO (SAML or a tenant's own OIDC provider) and SCIM.
* Anonymous or guest voting: only registered users vote.
* Native mobile apps (the web app is responsive).
* Weighted, delegated or proxy voting; ranked-choice tabulation.
* Data residency controls.
* Full survey tooling: free-text answers (VH-QST-007, Later), sections, conditional questions,
  saved progress, guest links and breakdowns across questions. Surveys have closed questions.

---

## 2. Personas and roles

Roles are platform **RBAC** roles, assigned to users or groups at a tenant and inherited
by its sub-tenants (DESIGN §6.3).

| Persona | Role | Goals |
|---------|------|-------|
| **Voter** | `voter` | see elections sent to me, vote once, see released results |
| **Election manager** | `election_manager`, scoped to election collections | build, open, close elections; watch turnout; release results |
| **Tenant admin** | `tenant_admin` | manage units, users, groups, role assignments, webhooks and the plan |
| **Observer** | `observer` | follow elections, live turnout and released results without changing anything |
| **Auditor** | `auditor` | read audit records, event history and webhook deliveries (never choices) |
| **Product administrator** | `product_admin` (root tenant) | find and support any tenant, change plans, edit metadata |
| **Product support** | `product_support` (root tenant) | the same, read-only |

| Id | Requirement | Priority |
|----|-------------|----------|
| VH-ROLE-001 | **An administrative role alone grants no vote**: voting needs the `voter` role in the election's tenant *and* membership in the election's eligibility snapshot (§4.3). | MVP |
| VH-ROLE-002 | Roles granted at an organization or unit apply in the units below it (inheritance); roles granted in a unit do not apply above it or in sibling units. | MVP |
| VH-ROLE-003 | An election manager acts only on elections in the collections assigned to them (§4.7); a tenant admin acts on all elections of the tenant subtree. | MVP |
| VH-ROLE-004 | Product roles exist only in the root tenant and give no access to tenant data through tenant APIs; cross-tenant access goes only through the Product Admin API (§5.4). | MVP |

---

## 3. Glossary

| Term | Meaning |
|------|---------|
| **Organization** | A tenant: a top-level organization (in the demo, a university) or one of its units. |
| **Org unit** | A part of an organization, such as a faculty, department or branch: a managed sub-tenant with its own users and elections. Units can contain units. |
| **Account** | A top-level tenant with its sub-tenants. The account holds the licence plan. |
| **Root tenant** | The product operator's tenant at the top of the tree; its users administer the product. |
| **Election** | Questions, a voting window, eligible groups, a quorum rule, a secrecy mode and a results visibility. In this document, unless a kind is named, it means all three kinds. The screens call the area *Voting*, the three together *activities*, and the role *voting manager*. |
| **Kind** | What an election is for: a formal *election*, a *poll* or a *survey* (§4.1). It chooses the words and suggests the settings of a draft; no rule depends on it. |
| **Voting method** | How a question is answered and counted: single choice, multiple choice, rating (§4.2). |
| **Group** | A user group in Resource Group (e.g. *Engineering students*); elections are sent to groups. |
| **Election collection** | A Resource Group group of elections; the scope of an election manager. |
| **Eligibility snapshot** | The users who may vote, resolved from the eligible groups when the election opens and frozen; the turnout denominator. |
| **Ballot** | One voter's answers to one election. |
| **Participation** | The fact that a voter has voted, without their answers. |
| **Secret ballot** | An election whose participation and choices are stored apart and never joined. |
| **Turnout** | Accepted ballots ÷ size of the eligibility snapshot. |
| **Quorum** | The minimum turnout (percentage or count) for a result to be valid. |
| **Reconciliation** | The check at close that counted totals equal the ballots accepted. |
| **Release** | A manager's action that publishes reconciled results to voters and integrations. |
| **Active election** | A scheduled or open election (licensing). |

---

## 4. Elections

### 4.1 Lifecycle

```mermaid
stateDiagram-v2
    [*] --> draft
    draft --> scheduled: schedule (future start)
    draft --> open: open now
    scheduled --> open: start time reached / open now
    scheduled --> draft: unschedule
    open --> closed: end time reached / close now
    closed --> released: release (reconciliation passed)
    draft --> [*]: delete
```

| Id | Requirement | Priority |
|----|-------------|----------|
| VH-ELE-001 | Managers create an election as a **draft**: title, description, one or more questions, voting window, eligible groups, quorum rule, secrecy mode and results visibility. | MVP |
| VH-ELE-002 | A draft can be edited freely, duplicated and deleted. | MVP |
| VH-ELE-003 | **Schedule** and **open** validate the election (≥ 1 question, each choice question has ≥ 2 options, window consistent, ≥ 1 eligible group, method settings valid) and check the plan (§10). | MVP |
| VH-ELE-004 | Opening **freezes** the questions, options, secrecy, quorum rule and the eligibility snapshot. Title, description and end time may still change. | MVP |
| VH-ELE-005 | Optional start and end times (timezone-aware, shown in the viewer's timezone); the election opens and closes automatically. | MVP |
| VH-ELE-006 | Managers can **close now** at any time and **extend** the end time while open. | MVP |
| VH-ELE-007 | A scheduled election can be **unscheduled** back to draft (frees its active slot). | MVP |
| VH-ELE-008 | Closed and released elections can be archived (hidden from default lists, still searchable) and restored. | Next |
| VH-ELE-009 | Templates (yes/no decision, council election, rating poll) and saving an election as a tenant template. | Next |
| VH-ELE-010 | A draft has a **kind**: *election*, *poll* or *survey*. It is frozen with the other settings. Lists show it and filter by it; voters, product administrators and webhooks see it. | MVP |
| VH-ELE-011 | The builder suggests settings by kind (election: 25% quorum, results after release; poll: no quorum, live results; survey: no quorum, results after release, questions may be skipped) and keeps what the manager has set. Surveys are worded as taking part, not as voting. | MVP |
| VH-ELE-012 | Vote Admin has a *Voting* menu with an entry for all and one per kind; the list shows what matters for the kind (quorum of elections, results setting of polls, response rate of surveys). | MVP |

### 4.2 Questions and voting methods

Each method is a plugin with ballot validation, counting rules and JSON schemas for its
settings, its voting form and its results (DESIGN §5, ADR-0013).

| Id | Method | Settings | Priority |
|----|--------|----------|----------|
| VH-QST-001 | **Single choice** | 2–50 options; optional *Abstain*; a *Yes / No* preset | MVP |
| VH-QST-002 | **Multiple choice** | 2–50 options; minimum and maximum selections | MVP |
| VH-QST-004 | **Rating** | scale 1–5 or 1–10, optional end labels | MVP |
| VH-QST-006 | **Ranking** | order 2–20 options; average rank | Later |
| VH-QST-007 | **Free text** | short answer; open elections only | Later |

| Id | Requirement | Priority |
|----|-------------|----------|
| VH-QST-010 | Each question is required or optional. | MVP |
| VH-QST-011 | Option order can be randomized per voter. | Next |
| VH-QST-012 | Questions and options can be reordered in the builder. | MVP |
| VH-QST-015 | A question may have a **longer text** under its title, written in Markdown (up to 10,000 characters): bold and italic text, headings, lists, tables, quotes and links. Managers preview it while they write; voters read it on the ballot. Raw HTML is never interpreted and nothing is loaded from other sites: an image is shown as a link, so no third party learns who opened a ballot. | MVP |
| VH-QST-020 | A new method can be added as a plugin without changing Election Manager, Ballot Box or Results Engine. | MVP |

### 4.3 Eligibility

Only registered users vote. An election is **sent to groups** (§7).

| Id | Requirement | Priority |
|----|-------------|----------|
| VH-AUD-006 | An election is sent to one or more **groups** of its tenant, each optionally with its nested groups. | MVP |
| VH-AUD-007 | At opening, the members of the eligible groups who hold `voter` in the election's tenant form the **eligibility snapshot**. Later group or role changes do not change it. | MVP |
| VH-AUD-010 | The snapshot size is shown to managers before and after opening (resolved count before, frozen count after) and is the turnout denominator. | MVP |
| VH-AUD-011 | Users outside the snapshot see "you are not eligible" without the election's content; users of other tenants get *not found*. | MVP |
| VH-AUD-012 | An election can target a faculty's groups from the university (managers of the university choose groups in its subtree). | MVP |

### 4.4 Voting rules

| Id | Requirement | Priority |
|----|-------------|----------|
| VH-VOT-001 | **One accepted ballot per voter per election**, enforced by the database even under concurrent submissions; a second submission answers "already voted". | MVP |
| VH-VOT-002 | A ballot is accepted only while the election is `open`, from a user in the snapshot with the `voter` role. | MVP |
| VH-VOT-003 | Required questions must be answered; answers are validated by the question's method. | MVP |
| VH-VOT-004 | Changing a submitted ballot is not possible (decision D4, §14). | Later |
| VH-VOT-005 | The voter receives a participation receipt (election, time, receipt id) that proves participation without revealing choices. | MVP |
| VH-VOT-007 | **Quorum**: none, a percentage of the snapshot, or a count. At close, results show whether quorum was met. | MVP |
| VH-VOT-008 | When the plan's voter limit for the election is reached, further ballots are refused with a clear message (§10). | MVP |

### 4.5 Secrecy

| Id | Mode | Managers see who voted? | Anyone sees what a person chose? | Tier |
|----|------|-------------------------|----------------------------------|------|
| VH-ANO-001 | **Open ballot** | yes (participation and turnout) | managers and auditors may export per-voter choices (Next) | all |
| VH-ANO-002 | **Secret ballot** | turnout only, never per person | **no**, never | Town Hall, Referendum |

| Id | Requirement | Priority |
|----|-------------|----------|
| VH-ANO-010 | Secret ballots: participation and choices are stored apart, with no shared key, voter id or timestamp on the stored choices; no API, export, event, log, trace, audit view or admin screen links them. | MVP |
| VH-ANO-011 | Voters see the secrecy mode before voting, in plain words. | MVP |
| VH-ANO-012 | The secrecy mode is frozen at opening. | MVP |
| VH-ANO-013 | Small-group protection: in secret elections, any breakdown with fewer than *k* ballots (default 3, a deployment setting) is suppressed. | MVP |
| VH-ANO-015 | The product makes **no claim of cryptographic anonymity**; the residual risk (an operator who holds both the database and the ballot sealing key) is stated in the voter help and the presenter guide. | MVP |

### 4.6 Results, reconciliation and release

| Id | Setting | Voters see results… | Priority |
|----|---------|---------------------|----------|
| VH-RES-005 | **After release** (default) | once a manager releases them | MVP |
| VH-RES-006 | **Live** | live while voting (open ballots only), and after release | MVP |

| Id | Requirement | Priority |
|----|-------------|----------|
| VH-RES-010 | Voters see aggregates only (counts, percentages, averages), never other voters' identities or individual ballots. | MVP |
| VH-RES-012 | At close the totals are **reconciled**: the counted total equals the accepted ballots (and, for secret elections, the stored sealed ballots). The outcome is shown to managers. | MVP |
| VH-RES-013 | A manager **releases** results only after reconciliation passed; release is final and recorded with who and when. | MVP |
| VH-RES-014 | Released results are visible to the snapshot's voters, observers and managers, and are sent to webhooks (§9). | MVP |
| VH-RES-015 | Results are counted exactly once even when the results service stops and restarts during voting; it catches up from where it stopped. | MVP |
| VH-RES-016 | Managers export released results (CSV of aggregates). | Next |

### 4.7 Election collections

| Id | Requirement | Priority |
|----|-------------|----------|
| VH-COL-001 | Tenant admins group elections into **collections** (e.g. *Student council*, *Faculty board*) and assign election managers per collection. | MVP |
| VH-COL-002 | Every election belongs to exactly one collection, chosen at creation. | MVP |

---

## 5. Panels

All four panels live in one web app; a user sees the panels their roles allow.

### 5.1 Voting panel — `/vote/:electionId`

| Id | Requirement | Priority |
|----|-------------|----------|
| VH-SP-001 | Intro: title, description, organization, number of questions, end time, secrecy mode, results visibility. | MVP |
| VH-SP-002 | Question flow with progress, back and next; method-specific inputs driven by the method's form schema. | MVP |
| VH-SP-003 | Review screen with all answers before submit. | MVP |
| VH-SP-004 | Confirmation with the participation receipt; link to results when visible. | MVP |
| VH-SP-005 | States: not yet open (countdown), closed, released (with results), already voted, not eligible, voter limit reached, sign-in required. | MVP |
| VH-SP-007 | Usable with keyboard and screen reader; works on 360-px-wide screens. | MVP |

### 5.2 User panel — `/me`

| Id | Requirement | Priority |
|----|-------------|----------|
| VH-UP-001 | **For you**: open elections I am eligible for and have not voted in, sorted by end time; new ones appear live (§8). | MVP |
| VH-UP-002 | **My votes**: elections I voted in (title, organization, date, status). For open ballots I see my own answers; for secret ballots only my receipt. | MVP |
| VH-UP-003 | **Results** of elections I was eligible for, once released; newly released results appear live. | MVP |
| VH-UP-004 | **My organization and roles**: my tenant, the roles I hold and where, my groups. | MVP |
| VH-UP-005 | **Profile**: name, email, password and linked sign-in providers (Keycloak account pages). | MVP |
| VH-UP-006 | Export my data. | Next |

### 5.3 Vote Admin panel — `/admin`

| Id | Requirement | Roles | Priority |
|----|-------------|-------|----------|
| VH-TA-001 | **Elections** list: filter by status and collection, search, quick actions (open, duplicate, close, release); active-slot indicator ("1 of 2 active elections"). | managers, admins, observers (read) | MVP |
| VH-TA-002 | **Election builder**: questions with method-specific editors, window, *Send to groups* with the resolved member count, quorum, secrecy, visibility; validation messages; paid-only options locked with an upgrade hint. | managers, admins | MVP |
| VH-TA-003 | **Live dashboard**: turnout over time, % of snapshot, quorum progress, per-option counts for open ballots; updates live (§8). | managers, admins, observers | MVP |
| VH-TA-004 | **Close, reconcile, release** screen: reconciliation outcome, quorum outcome, release button. | managers, admins | MVP |
| VH-TA-005 | **Users**: list, invite by email, disable; roles held. | tenant admins | MVP |
| VH-TA-006 | **Groups**: tree, members, nested groups, roles assigned to a group (§7). | tenant admins | MVP |
| VH-TA-007 | **Role assignments**: assign roles to users and groups at the organization or a unit; collection scope for managers. | tenant admins | MVP |
| VH-TA-008 | **Org units**: create sub-tenants under the organization or another unit, see the tree, act in a unit (organization switcher). | tenant admins | MVP |
| VH-TA-009 | **Collections**: create, rename, assign managers (§4.7). | tenant admins | MVP |
| VH-TA-010 | **Licence and usage**: plan, limits, usage per metric, plan comparison, change plan. | tenant admins | MVP |
| VH-TA-011 | **Webhooks**: endpoints, subscribed events, credential (stored in CredStore, never shown), test delivery, delivery history (§9). | tenant admins; auditors read history | MVP |
| VH-TA-012 | **Audit and event history**: who created, opened, closed, released, changed roles, groups and webhooks; lifecycle events. | auditors, tenant admins | MVP |
| VH-TA-013 | **Overview**: active elections, ballots this month, average turnout, usage against the plan. | admins, managers, observers | MVP |
| VH-TA-014 | **Guide**: what the user's roles let them do in this panel, by category, in short steps. | all roles of the panel | MVP |

### 5.4 Product Admin panel — `/product`

A Django-admin-like panel for users of the root tenant: every gear contributes its
resources; lists with search and filters; detail forms generated from each resource's
schema.

| Id | Requirement | Roles | Priority |
|----|-------------|-------|----------|
| VH-SA-001 | **Overview**: tenants, users, elections (active / total), ballots per day, sign-ups per day, tenants per plan (charts). | both | MVP |
| VH-SA-002 | **Tenants**: search by name, id, plan, status; detail with sub-tenant tree, users, plan and usage, elections (metadata only). | both | MVP |
| VH-SA-003 | **Users**: search by name, email, id; detail with tenant, roles, groups, sign-in methods, last sign-in. | both | MVP |
| VH-SA-004 | **Elections**: search across tenants; detail with metadata, settings, turnout, voter count against the limit; never choices. | both | MVP |
| VH-SA-005 | **Edit metadata** of any resource that its gear marks editable (never secrets, never ballot choices), with a mandatory reason. | `product_admin` | MVP |
| VH-SA-006 | **Change plan** and set per-account overrides, with a reason. | `product_admin` | MVP |
| VH-SA-007 | Suspend and reactivate a tenant, with a reason. | `product_admin` | Next |
| VH-SA-011 | **Audit**: every product-admin write, filterable. | both (read) | MVP |
| VH-SA-012 | **Guide**: what product staff can do in this panel, by category, in short steps. | both | MVP |
| VH-SA-020 | The first product administrator (Platform Administrator) is provisioned by the deployment; others are invited from the panel. | — | MVP |

---

## 6. Identity, organizations and access

Users are managed by **Account Management** and sign in through **Keycloak** (OIDC).

### 6.1 Sign-up and sign-in

| Id | Requirement | Priority |
|----|-------------|----------|
| VH-AUTH-001 | **Self-registration** with email and password creates a user and a new organization (name asked at sign-up) on the free tier; the user becomes its `tenant_admin`, `election_manager` and `voter`. Can be switched off per deployment. | MVP |
| VH-AUTH-002 | **Email confirmation**: a self-registered user confirms their email before the first sign-in completes; the link can be resent. | MVP |
| VH-AUTH-003 | **Forgot password**: a reset link by email from the sign-in page. | MVP |
| VH-AUTH-004 | **Social login** with GitHub and Google (each enabled by configuration). A first social sign-in links to an existing account with the same verified email, or continues to sign-up (organization name) with the email already confirmed by the provider. | MVP |
| VH-AUTH-005 | **Invitations**: tenant admins invite by email; the invitee sets a password (or uses social login with the invited email) and joins the inviting organization. | MVP |
| VH-AUTH-006 | Sign-in, confirmation and reset pages are Keycloak's, themed to look like VoteHub; brute-force protection on. Sign-up pages are VoteHub's, so that every user is created through Account Management with a tenant. | MVP |
| VH-AUTH-007 | Passwords: minimum length 12, checked against a common-password list (Keycloak password policy). | MVP |
| VH-AUTH-008 | Sessions follow the realm settings (demo: 30 minutes idle, 10 hours maximum); signing out ends the session. | MVP |
| VH-AUTH-009 | Two-factor authentication (TOTP) for product administrators. | Next |
| VH-AUTH-010 | **Import from GitHub**: a tenant admin lists the members of a GitHub organization or team with a GitHub access token of their own, sees who is not in VoteHub yet, and invites the people they choose with one role. Many people hide their email on GitHub, so the admin can enter or correct it. The token is used for that one request and never stored or logged. Someone invited at the email GitHub shows for them can sign in with GitHub, where that sign-in is on, and confirms the email once unless the GitHub organization has verified its domain; others set a password from the mail. | MVP |

### 6.2 Organizations

| Id | Requirement | Priority |
|----|-------------|----------|
| VH-ORG-003 | A self-registered user's organization is a new top-level tenant (an account). | MVP |
| VH-ORG-004 | Tenant admins create units (managed sub-tenants, nested as needed) and administer them by inheritance. | MVP |
| VH-ORG-005 | Tenants a user cannot access are never disclosed (*not found*, not *forbidden*). | MVP |
| VH-ORG-008 | A user belongs to exactly one tenant; access elsewhere in the subtree comes from role assignments and groups. | MVP |
| VH-ORG-009 | The organization switcher lets a user act in a sub-tenant where they hold a role. | MVP |
| VH-ORG-006 | Rename an organization; delete a unit with no active elections. | Next |

### 6.3 Authorization

| Id | Requirement | Priority |
|----|-------------|----------|
| VH-AZ-001 | Every business record belongs to exactly one tenant; every read and write is filtered by the tenants the caller may access, as decided by the platform's policy decision point. | MVP |
| VH-AZ-002 | Top-level tenants are isolation barriers: neither siblings nor the root see into them through tenant APIs. | MVP |
| VH-AZ-004 | Every endpoint checks a (resource type, action) permission; the policy is configuration (RBAC), not code. | MVP |

---

## 7. Groups

| Id | Requirement | Priority |
|----|-------------|----------|
| VH-GRP-001 | Tenant admins create, rename and delete **user groups** (e.g. "Engineering students") and manage membership; groups can be nested. Groups are Resource Group groups of Account Management's user-group type. | MVP |
| VH-GRP-002 | An election is **sent to one or more groups** (optionally including nested groups). Eligibility is resolved from Resource Group at opening and frozen. | MVP |
| VH-GRP-003 | When an election opens, every eligible member is notified (email and in-app); reminders go to members who have not voted (open ballots; for secret ballots, to everyone who has not voted, without revealing to admins who that is). | MVP |
| VH-GRP-004 | Roles can be assigned to a group (e.g. all of "Engineering students" get `voter` in the Faculty of Engineering). | MVP |
| VH-GRP-005 | Election collections (the scope of an election manager) are Resource Group groups of elections. | MVP |

---

## 8. Live results

| Id | Requirement | Priority |
|----|-------------|----------|
| VH-LIVE-001 | Election charts (turnout over time, per-option counts, quorum progress) in the Vote Admin panel update **within 2 seconds of a vote being accepted**, without reloading or polling. | MVP |
| VH-LIVE-002 | Updates are delivered through **Event Broker** subscriptions (server-sent events) to the browser; the dashboard recovers after a disconnect by reloading the current figures and resubscribing. | MVP |
| VH-LIVE-003 | Voters see live charts only when the election's results visibility is `live`; otherwise only turnout is live, and only for managers, observers and tenant admins. | MVP |
| VH-LIVE-004 | Secret elections stream **turnout only**; vote choices are never in a live event. | MVP |
| VH-LIVE-005 | The user panel shows new elections sent to me and results released to me live (events addressed to me). | MVP |
| VH-LIVE-006 | VoteHub's event **topics and event types are GTS types registered in Types Registry** with JSON schemas, and payloads are validated against them at publish. | MVP |

---

## 9. Notifications and integrations

| Id | Requirement | Priority |
|----|-------------|----------|
| VH-NOT-001 | Emails (Keycloak): confirmation, password reset, invitation (set password). | MVP |
| VH-NOT-002 | Emails (VoteHub): you are invited to vote, reminder before close, results released. | MVP |
| VH-NOT-003 | In-app: "For you" badge with the count of open elections awaiting my vote, updated live. | MVP |
| VH-NOT-004 | Per-user opt-out of reminder emails. | Next |
| VH-INT-001 | **Webhooks**: tenant admins register HTTPS endpoints for lifecycle events (`opened`, `closed`, `released`); released results carry the result summary. | MVP |
| VH-INT-002 | Webhook calls go through the platform's outbound gateway (**OAGW**) with the tenant's credential from **CredStore**; rotating the credential needs no VoteHub change. | MVP |
| VH-INT-003 | Deliveries are retried with backoff; every attempt is recorded (status, code, time) and visible to auditors; a *test* button sends a sample event. | MVP |
| VH-INT-004 | Per-tenant outbound rate limits. | MVP |
| VH-INT-005 | Payloads never contain ballot choices of individual voters, nor secrets. | MVP |

---

## 10. Licensing

### 10.1 Tiers

| | **Show of Hands** | **Town Hall** | **Referendum** |
|---|---|---|---|
| Plan id | `show_of_hands` | `town_hall` | `referendum` |
| Positioning | try it with one group | for a unit or association | for a whole organization |
| Voters per election | **25** | **200** | **10,000** |
| Active elections (per account) | **1** | **2** | **10** |
| Secret ballots | — | ✓ | ✓ |
| Self-service switch | default | ✓ | ✓ |
| List price (illustrative, no payment) | $0 | $49 / month | $299 / month |

Product administrators can give any account overrides (limits and features).

### 10.2 Metrics and features

| Metric / feature | Kind | Counted when | Released when |
|------------------|------|--------------|---------------|
| `active_elections` | allocation, per account | an election is scheduled or opened | it is closed or unscheduled |
| `voters_per_election` | limit, per election | a ballot is accepted | never |
| `secret_ballots` | feature | checked when scheduling or opening a secret election | — |

### 10.3 Behaviour

| Id | Requirement | Priority |
|----|-------------|----------|
| VH-LIC-001 | New accounts start on Show of Hands. | MVP |
| VH-LIC-002 | Tenant admins of the account switch between plans at any time without payment. | MVP |
| VH-LIC-003 | An account's limits are its plan's values plus overrides; editing the catalog affects accounts on the next plan assignment. | MVP |
| VH-LIC-004 | Scheduling or opening beyond `active_elections` is refused with a message naming the limit and an upgrade link. | MVP |
| VH-LIC-006 | `voters_per_election` is fixed on the election when it is scheduled or opened; an upgrade raises it for the account's scheduled and open elections; a downgrade does not lower it. | MVP |
| VH-LIC-007 | Secret ballots are locked in the builder on plans without `secret_ballots`. | MVP |
| VH-LIC-008 | **Downgrades are never blocked** and never close or delete anything; new allocations are refused until usage is under the new limit. | MVP |
| VH-LIC-009 | Limit checks fail closed: if a check cannot be made, the operation fails with a retryable error. | MVP |
| VH-LIC-010 | The License page shows plan, limits, usage per metric, a plan comparison, and "custom" marks on overridden values. | MVP |
| VH-LIC-013 | Billing: payment collection, invoices, trials. | Later |

---

## 11. Non-functional requirements

### 11.1 Security and privacy

| Id | Requirement |
|----|-------------|
| VH-NFR-SEC-002 | TLS everywhere outside the local launcher. |
| VH-NFR-SEC-003 | Secret ballots meet VH-ANO-010, verified by automated leak tests over APIs, events, logs and admin resources. |
| VH-NFR-SEC-004 | Tenant isolation verified by automated tests for every endpoint. |
| VH-NFR-SEC-005 | Security-relevant tenant actions and every product-admin write are audited (who, what, when, reason); audit records are append-only. |
| VH-NFR-SEC-006 | OWASP ASVS level 2 as the baseline for web and API. |
| VH-NFR-SEC-007 | No ballot choices in notifications, logs, traces or audit views; credentials live only in CredStore. |

### 11.2 Performance and scale

| Id | Requirement |
|----|-------------|
| VH-NFR-PERF-001 | Cast a ballot: p95 < 300 ms server time. |
| VH-NFR-PERF-002 | One election receives 10,000 ballots within 10 minutes without errors; live charts keep the 2-second target (VH-LIVE-001). |
| VH-NFR-PERF-003 | Product Admin searches answer in < 1 s for 10k tenants / 1M users. |
| VH-NFR-PERF-004 | Voting panel first load < 2 s on a mid-range phone over 4G. |

### 11.3 Data

| Id | Requirement |
|----|-------------|
| VH-NFR-DATA-001 | Users can export their data. Deleting a user removes identity data; open-ballot choices become anonymous counts; secret ballots are unaffected. |
| VH-NFR-DATA-003 | Election data is kept until the organization deletes it. |

### 11.4 Usability and accessibility

| Id | Requirement |
|----|-------------|
| VH-NFR-UX-001 | WCAG 2.1 AA for all panels. |
| VH-NFR-UX-002 | Responsive from 360 px; the voting panel is designed mobile-first. |
| VH-NFR-UX-003 | English first; UI strings externalized; dates and numbers localized. |
| VH-NFR-UX-004 | Light, dark and system modes in every panel. |
| VH-NFR-UX-005 | Users choose a skin. My VoteHub and Voting offer Classic, Civic, Ballot paper, Grid, Soft, Console and Campaign; Vote Admin and Product Admin offer Classic and Soft. Every skin has a light and a dark variant and meets VH-NFR-UX-001 and -002. |

### 11.5 Deployment and operations

| Id | Requirement |
|----|-------------|
| VH-DEP-001 | **Desktop**: one command starts the whole product on a laptop (PostgreSQL, Keycloak, secret store, Event Broker, mail and webhook receivers, VoteHub); works offline after the first setup; social login is the only feature that needs the internet. |
| VH-DEP-002 | **Cloud**: Kubernetes with Helm; platform services and each VoteHub gear run as separate services; Event Broker and Flight Control run with replicas. |
| VH-DEP-003 | Both shapes run the same code and pass the same scenario test; switching is configuration only. |
| VH-NFR-OPS-002 | Health and readiness endpoints; structured logs; traces and metrics through OpenTelemetry. |
| VH-NFR-OPS-003 | Configuration per environment in files; secrets only from the environment or CredStore. |
| VH-NFR-OPS-004 | The REST API is documented by OpenAPI, served at `/cf/docs`. |

---

## 12. Release scope

### 12.1 Mock release (plan phase 6)

A clickable demo with real sign-in and tenancy:

* **Real**: sign-up, confirmation, reset and social login; universities, faculties,
  users, invitations; groups; role assignments (or the interim policy, ADR-0004); the
  License page with the three tiers; the Platform Administrator and Product Admin tenant
  and user search.
* **Mocked (badged `MOCK`)**: election builder, voting, my votes, live dashboards (fake
  stream with the real event shapes), close / reconcile / release, webhooks, audit,
  election search and charts in Product Admin.

### 12.2 MVP (plan phases 7–8)

Everything marked **MVP**, with no mocks left, and VH-DEMO-001 green on both shapes.

### 12.3 Next / Later

Everything marked **Next** and **Later**, prioritized after MVP feedback.

---

## 13. Success metrics

For the demo (gears-rust#6713):

| Metric | Target |
|--------|--------|
| Scenario e2e (VH-DEMO-001) | green on every pull request (desktop) and nightly (Kubernetes) |
| Vote → chart latency | p95 ≤ 2 s at 10,000 voters |
| Results after a Results Engine restart | equal to Ballot Box's count, every run |
| Secret-ballot and tenant-isolation leak tests | 0 findings |
| Platform gaps found | each filed upstream and linked from `docs/arch/gears.md` |
| Time for a new developer from clone to `make demo-switch` | ≤ 30 minutes |

For the product, were it run as a service: activation (new accounts that open an
election within 24 h) ≥ 40%; median time from sign-up to first open election ≤ 5 min;
average turnout on group elections ≥ 50%.

---

## 14. Decisions on former open questions

Revision 1 listed open questions; each is decided below. A decision can be reopened in
review; DESIGN and ADRs follow these decisions.

| # | Question | Decision | Why |
|---|----------|----------|-----|
| D1 | Prices of Town Hall and Referendum; self-service or sales-assisted? | Illustrative list prices $49 and $299 per account per month, shown on the License page; both plans self-service; no payment in the first release. | The demo shows plan switching, not billing (§1.4). |
| D2 | Voter limit fixed at publish time, or following the current plan? | Fixed on the election at scheduling or opening; an upgrade raises it for scheduled and open elections; a downgrade never lowers it (VH-LIC-006). | Voters never lose a vote mid-election; upgrades help at once. |
| D3 | Public links that require sign-in for free accounts? | Obsolete: only registered users in the snapshot vote (VH-AUD-006/007). | gears-rust#6713: registered voters only. |
| D4 | Change vote (resubmission) before close? | No: one accepted ballot, no changes (VH-VOT-004 moved to Later). | The issue asks for one ballot; resubmission complicates exactly-once counting and is impossible for secret ballots. |
| D5 | Small-group threshold *k*: per organization? | *k* = 3, a deployment setting; not per organization (VH-ANO-013). | Fewer knobs; the guarantee should not be weakened by a tenant. |
| D6 | Which social providers in MVP? | GitHub and Google, each enabled by configuration (VH-AUTH-004). | What Keycloak brokers out of the box; enough for the demo. |
| D7 | Data residency? | Out of scope for the first release (§1.4). | No residency requirement in the issue. |
| D8 | Members per organization and organizations per account limits? | Dropped: users are managed by Account Management; licensing limits elections and voters only (§10). | The issue's tiers and AM's model. |
| D9 | Keep many organizations per user and tab-pinned organizations? | No: one tenant per user; other access through roles and groups (VH-ORG-008). | Account Management's user model. |
| D10 | Separate products for polls and surveys? | No: one model with a kind (VH-ELE-010); all kinds count towards the plan's limits. | They share the audience, one ballot per person, secrecy and counting ([ADR-0019](ADR/0019-elections-polls-and-surveys-one-model.md)). |

---

## 15. Dropped requirements

Kept for traceability with revision 1.

| Id | Was | Why dropped |
|----|-----|-------------|
| VH-AUD-001…005 | Organization, sub-organization, selected-member, link and public anonymous audiences | Replaced by groups (VH-AUD-006/007); registered voters only. |
| VH-ANO-003 | Public anonymous mode | Registered voters only. |
| VH-ANO-014 | Free-text warning in anonymous modes | No free text in MVP. |
| VH-QST-003 | Yes / No as its own type | A single-choice preset (VH-QST-001). |
| VH-QST-005, -008, -013, -014 | NPS, date slots, option images, conditional questions | Not needed for the demo; may return as method plugins. |
| VH-RES-001…004, -011 | Admins-only / after voting / after close / always visibility | Replaced by *after release* and *live* (VH-RES-005/006). |
| VH-VOT-006, -030 | Save progress; public-link rate limits | Short ballots; no public links. |
| VH-SRV-001…010 | Survey lifecycle | Renamed and revised as VH-ELE-001…009. |
| VH-ID-001…009 | Built-in identity | Keycloak and Account Management (VH-AUTH-*). |
| VH-ORG-001, -002, -007 | Many organizations per user, tab-pinned organizations, ownership transfer | One tenant per user (D9); roles replace ownership. |
| VH-INV-001…006 | Built-in invitations | Account Management invitations (VH-AUTH-005). |
| VH-AZ-003 | Survey author role | `election_manager` with collection scope. |
| VH-TA-* (revision 1) | Members, invitations, sub-organizations screens | Revised as VH-TA-005…013 on platform APIs. |
| VH-SA-008, -009, -010, -012 | User actions, break-glass access, operator management, catalog view | Not needed for the demo; product roles are RBAC assignments in the root tenant. |
| VH-LIC-005, -011, -012 | Member/organization limits, 3 free accounts per user, usage ledger | Limits dropped (D8); usage lives in platform Quota Enforcement. |
| VH-NFR-SEC-001 | Password hashing and token storage | Keycloak owns credentials. |
| VH-NFR-DATA-002 | Backups | An operator concern of the deployment, not of the demo. |
| VH-NFR-OPS-001 | `docker compose up` with a single backend | Replaced by VH-DEP-001. |
