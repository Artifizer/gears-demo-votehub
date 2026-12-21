# VoteHub — Product Requirements

| | |
|---|---|
| Status | Draft for review |
| Plan | [PLAN.md](PLAN.md) — phase 1 |
| Next | [DESIGN.md](DESIGN.md), [ADR/](ADR/), [arch/](arch/) |
| Built for | [gears-rust#6713 — Demo application for Platform v1.0](https://github.com/constructorfabric/gears-rust/issues/6713) |

## 0. Alignment with gears-rust#6713

VoteHub is the demo application requested in
[gears-rust#6713](https://github.com/constructorfabric/gears-rust/issues/6713) for
[Gears Platform 1.0](https://github.com/constructorfabric/gears-rust/issues/5448). The
issue's scenario and gear table take precedence: **where this section conflicts with
§1–§14, this section wins.** The body will be rewritten to match in the next PRD
revision.

**Demo scenario (MVP acceptance).** A university election manager opens a faculty
council election for the Engineering student group. A registered student votes once; a
second submission is rejected; a staff member outside the group cannot vote; a user
from another university cannot see the election. The manager watches turnout rise,
closes voting, sees quorum and reconciled totals, and releases the results. The Results
Engine is stopped and restarted during voting and catches up without double counting.
Released results reach a webhook through OAGW with tenant credentials from CredStore.

| Area | Change to this PRD |
|------|--------------------|
| Terminology | The domain object is an **election** (a one-question election is shown as a *poll*). "Survey" below means election. |
| Identity (§6.1) | Sign-in through **Keycloak (OIDC)**, users managed by **Account Management**. Both ways in are MVP: **self-registration** with email + password, **email confirmation** and **forgot password**, and **social login** (GitHub, Google) brokered by Keycloak; and **invitations** by tenant admins. See §0.1. VH-ID-003 changes: a self-registered user creates a new organization at sign-up instead of getting a personal workspace. |
| Organizations (§6.2) | A user belongs to **one tenant**; access to faculties comes from role assignments at sub-tenants and groups. Dropped: VH-ORG-001 (many organizations per user), VH-ORG-002 (tab-pinned tokens). Universities are top-level tenants; faculties are managed sub-tenants. To join an existing organization a user needs an invitation. |
| Roles (§2, §6.4) | Replaced by RBAC roles: `tenant_admin`, `election_manager` (scoped to election collections), `voter`, `observer`, `auditor`; at the root tenant `product_admin`, `product_support`. **An administrative role alone grants no vote.** |
| Audience (§4.3) | **User groups become MVP** (VH-AUD-006) and are **Resource Group** groups: an election is **sent to one or more groups**; eligibility = their members, **frozen as a snapshot at opening** (turnout denominator); each member is notified. Dropped: VH-AUD-004 (outsiders via link) and VH-AUD-005 (public anonymous link) — registered voters only. See §0.1. |
| Live dashboards (§4.6, §5.3) | **Charts update as soon as votes arrive**, driven by **Event Broker** events (no polling); VoteHub registers its topics and event types as GTS types in **Types Registry**. See §0.1. |
| Anonymity (§4.5) | "Anonymous polls" = **secret ballots** (participation and choices stored apart; no cryptographic claim). VH-ANO-003 (public anonymous) dropped. Secret ballots remain a paid feature. |
| Voting rules (§4.4) | One accepted ballot per voter, enforced by the database. Change vote (VH-VOT-004) default **off**, unavailable for secret ballots. **Quorum** (VH-VOT-007) becomes MVP. |
| Question types (§4.2) | MVP methods: **single choice, multiple choice, rating**, each an in-process plugin with validation, counting and schemas (yes/no is a single-choice preset). |
| Results (§4.6) | New MVP rule: **reconcile at close, then a manager releases** the tally; voters see results only after release unless the election is `live`. Live turnout during voting. |
| Integrations (new, MVP) | Webhooks for lifecycle events and released results via **OAGW + CredStore**, per-tenant limits, delivery history; invitations and reminders through Notification Manager. |
| Tenant admin panel (§5.3) | = issue's *Vote Admin interface*: adds groups, role assignments, collections, webhooks, event and delivery history (auditors), charts. |
| System admin panel (§5.4) | = issue's *Product admin interface*: Django-admin-like view/edit of all metadata except secrets and ballot choices, for root-tenant users. Break-glass observer tokens (VH-SA-009) dropped. |
| Licensing (§9) | Metrics become `active_elections`, `voters_per_election`, feature `secret_ballots`; `organizations` and `members_per_organization` limits are dropped for the demo (users are managed by Account Management). Tiers and numbers unchanged. |
| Operations (§10.5) | **Two deployment shapes**: **desktop** (launcher with Postgres, Keycloak, secret store, mail/HTTP receiver; offline after setup) and **cloud** (Kubernetes with Helm, gears out of process). See §0.1. |

### 0.1 Platform-backed requirements

These requirements make VoteHub use what Gears provides. All are **MVP**: they are
designed now ([DESIGN.md](DESIGN.md)) and implemented in plan phases 6–8.

**Live results (Event Broker, Types Registry)**

| Id | Requirement |
|----|-------------|
| VH-LIVE-001 | Survey charts (turnout over time, per-option counts, quorum progress) in the tenant admin panel update **within 2 seconds of a vote being accepted**, without reloading or polling. |
| VH-LIVE-002 | Updates are delivered through **Event Broker** subscriptions (server-sent events) to the browser; the dashboard recovers after a disconnect by reloading the current figures and resubscribing. |
| VH-LIVE-003 | Voters see live charts only when the election's results visibility is `live`; otherwise only turnout is live, and only for managers and observers. |
| VH-LIVE-004 | Secret elections stream **turnout only**; vote choices are never in a live event. |
| VH-LIVE-005 | The user panel shows new elections sent to me and results released to me live (events addressed to me). |
| VH-LIVE-006 | VoteHub's event **topics and event types are GTS types registered in Types Registry** with JSON schemas, and payloads are validated against them at publish. |

**Groups (Resource Group)**

| Id | Requirement |
|----|-------------|
| VH-GRP-001 | Tenant admins create, rename and delete **user groups** (e.g. "Engineering students") and manage membership; groups can be nested. Groups are Resource Group groups of Account Management's user-group type. |
| VH-GRP-002 | An election is **sent to one or more groups** (optionally including nested groups). Eligibility is resolved from Resource Group at opening and frozen. |
| VH-GRP-003 | When an election opens, every eligible member is notified (email and in-app); reminders go to members who have not voted (non-secret elections; for secret ones, to everyone who has not voted, without revealing to admins who that is). |
| VH-GRP-004 | Roles can be assigned to a group (e.g. all of "Engineering students" get `voter` in the Faculty of Engineering). |
| VH-GRP-005 | Election collections (the scope of an election manager) are Resource Group groups of elections. |

**Sign-up and sign-in (Keycloak)**

| Id | Requirement |
|----|-------------|
| VH-AUTH-001 | **Self-registration** with email and password creates a user and a new organization (name asked at sign-up) on the free tier; the user becomes its `tenant_admin`, `election_manager` and `voter`. Can be switched off per deployment. |
| VH-AUTH-002 | **Email confirmation**: a self-registered user must confirm their email before the first sign-in completes; the link can be resent. |
| VH-AUTH-003 | **Forgot password**: a reset link by email from the sign-in page. |
| VH-AUTH-004 | **Social login** with GitHub and Google (each enabled by configuration). A first social sign-in either links to an existing account with the same verified email, or continues to sign-up (organization name) with the email already confirmed by the provider. |
| VH-AUTH-005 | **Invitations**: tenant admins invite by email; the invitee sets a password (or uses social login with the invited email) and joins the inviting organization. |
| VH-AUTH-006 | Sign-in, registration, confirmation and reset pages are Keycloak's, themed to look like VoteHub. Brute-force protection on. |

**Deployment shapes**

| Id | Requirement |
|----|-------------|
| VH-DEP-001 | **Desktop**: one command starts the whole product on a laptop (PostgreSQL, Keycloak, secret store, Event Broker, mail and webhook receivers, VoteHub); works offline after the first setup; social login is the only feature that needs the internet. |
| VH-DEP-002 | **Cloud**: Kubernetes with Helm; platform services and each VoteHub gear run as separate services; Event Broker and Flight Control run with replicas. |
| VH-DEP-003 | Both shapes run the same code and pass the same scenario test; switching is configuration only. |

Requirement ids have the form `VH-<AREA>-NNN`. Priority: **MVP** (needed for the first
release), **Next** (soon after), **Later** (on the roadmap, not committed). Words like
*must* and *should* follow RFC 2119.

---

## 1. Vision

VoteHub lets any organization ask its people a question and get a trustworthy answer
fast. An admin builds a survey in minutes, chooses who may vote and whether votes are
anonymous, and watches results arrive on a live dashboard. Voters answer in a clean,
mobile-friendly flow and can always find what they voted on and, when allowed, what
everyone decided.

### 1.1 Problem

* Generic form tools do not know who belongs to an organization: they cannot guarantee
  one vote per person, restrict the audience, or show turnout against the eligible group.
* Tools that do enforce identity rarely offer real anonymity: admins can usually see who
  voted what.
* Teams with sub-units (departments, chapters, classes) need one place with separate
  data per unit and a roll-up for the parent.

### 1.2 Target customers

| Segment | Typical use |
|---------|-------------|
| Companies and teams | pulse surveys, decisions, retrospectives, event planning |
| HR and people teams | engagement surveys (anonymous), policy feedback |
| Associations, clubs, unions | member votes, board elections (non-binding) |
| Schools and universities | class polls, student council votes |
| Communities and open-source projects | roadmap prioritization, public polls |

### 1.3 Goals

1. A new user publishes a first survey within 5 minutes of signing up.
2. Every eligible voter votes at most once per survey; anonymous ballots cannot be tied
   back to a voter, by tenant admins or by platform operators.
3. Each organization's data is isolated from every other organization's.
4. The free tier is useful on its own; the paid tiers unlock scale and anonymity.
5. Platform operators can find and support any tenant without reading private ballots.

### 1.4 Non-goals (first release)

* Legally binding elections, certified voting, end-to-end verifiable cryptographic voting.
* Billing and payment collection (plans switch without payment; see §9).
* Enterprise SSO (SAML/OIDC per tenant), SCIM provisioning.
* Native mobile apps (the web app is responsive).
* Weighted or delegated voting (proxy votes).

---

## 2. Personas and roles

| Persona | Role(s) | Goals |
|---------|---------|-------|
| **Voter** | any user eligible for a survey; or an anonymous guest on a public link | answer quickly, trust anonymity, see results when allowed |
| **Member** | `member` of an organization | see open surveys, vote, review own history |
| **Tenant admin** | `admin` of an organization | build and run surveys, manage members and invitations, read dashboards |
| **Organization owner** | `owner` of an organization | everything an admin does, plus plan changes, child organizations, ownership |
| **Platform operator** | platform role in the root organization: `platform_owner`, `platform_admin`, `platform_support`, `platform_billing` | find tenants, users and surveys; support customers; manage plans and limits; keep the platform healthy |

Roles within an organization: `owner` > `admin` > `member`. The **effective role** is the
highest of the direct role and any `owner`/`admin` role held in an ancestor
organization (see §8.3).

---

## 3. Glossary

| Term | Meaning |
|------|---------|
| **Organization** | A tenant: the owner of surveys, members and data. May have a parent organization. |
| **Account** | A top-level organization together with its child organizations. The account holds the plan. |
| **Root organization** | The platform operator's organization at the top of the tree. Its members administer the system. |
| **Survey** | A set of one or more questions sent to an audience. A one-question survey is called a *poll* in the UI. |
| **Audience** | Who may vote in a survey. |
| **Ballot** | One voter's answers to one survey. |
| **Participation** | The fact that a voter has voted in a survey, without their answers. |
| **Turnout** | Ballots cast ÷ eligible voters (when the audience is a known group). |
| **Active survey** | A survey that is scheduled or open (published and not yet closed). |
| **Voter (licensing)** | A distinct person or anonymous guest who has cast a ballot in a survey. |

---

## 4. Surveys

### 4.1 Lifecycle

```mermaid
stateDiagram-v2
    [*] --> draft
    draft --> scheduled: publish with future start
    draft --> open: publish now
    scheduled --> open: start time reached
    scheduled --> draft: unpublish
    open --> closed: end time reached / close now / voter limit reached*
    closed --> archived: archive
    archived --> closed: restore
    draft --> [*]: delete
```

\* Reaching the plan's voter limit stops *new* voters; see VH-LIC-006.

| Id | Requirement | Priority |
|----|-------------|----------|
| VH-SRV-001 | Admins create a survey as a **draft** with a title, optional description (plain text with basic formatting), and one or more questions. | MVP |
| VH-SRV-002 | A draft can be edited freely, duplicated, and deleted. | MVP |
| VH-SRV-003 | **Publish** validates the survey (≥1 question, each choice question has ≥2 options, schedule consistent) and moves it to `scheduled` or `open`. Publishing counts against the `active_surveys` limit. | MVP |
| VH-SRV-004 | Once a survey has received a ballot, its questions and options are **frozen**. Title, description, end time and results visibility may still change. | MVP |
| VH-SRV-005 | Optional **start** and **end** times (timezone-aware; shown in the viewer's timezone). The survey opens and closes automatically. | MVP |
| VH-SRV-006 | Admins can **close now** at any time and **extend** the end time while open. | MVP |
| VH-SRV-007 | A scheduled survey can be **unpublished** back to draft (frees its active slot). | MVP |
| VH-SRV-008 | Closed surveys can be **archived** (hidden from default lists, still searchable and reportable) and restored. | Next |
| VH-SRV-009 | **Templates**: start from a built-in template (pulse check, meeting time, NPS, retrospective, yes/no decision) or save a survey as an organization template. | Next |
| VH-SRV-010 | Reopen a closed survey (counts against `active_surveys` again). | Later |

### 4.2 Question types

| Id | Type | Settings | Priority |
|----|------|----------|----------|
| VH-QST-001 | **Single choice** | 2–50 options; optional "Other (please specify)" | MVP |
| VH-QST-002 | **Multiple choice** | 2–50 options; min and max selections | MVP |
| VH-QST-003 | **Yes / No** (optionally with *Abstain*) | — | MVP |
| VH-QST-004 | **Rating scale** | 1–5 or 1–10, optional end labels, stars or numbers | MVP |
| VH-QST-005 | **NPS** | 0–10 with standard detractor/passive/promoter scoring | Next |
| VH-QST-006 | **Ranking** | order 2–20 options; results by average rank (Borda count) | Next |
| VH-QST-007 | **Free text** | short or long; max length | Next |
| VH-QST-008 | **Date / time slot** | pick one or many from proposed slots (meeting scheduling) | Later |

Common settings:

| Id | Requirement | Priority |
|----|-------------|----------|
| VH-QST-010 | Each question is required or optional. | MVP |
| VH-QST-011 | Option order can be randomized per voter. | MVP |
| VH-QST-012 | Questions can be reordered; options can be reordered (drag and drop). | MVP |
| VH-QST-013 | Optional image per option. | Later |
| VH-QST-014 | Conditional questions (show question B if answer to A is X). | Later |

### 4.3 Audience

| Id | Audience | Who may vote | Priority |
|----|----------|--------------|----------|
| VH-AUD-001 | **Organization** | every member of the organization at the time they vote | MVP |
| VH-AUD-002 | **Organization and sub-organizations** | members of the organization or of any descendant | Next |
| VH-AUD-003 | **Selected members** | a list of members chosen by the admin | Next |
| VH-AUD-004 | **Link, sign-in required** | any signed-in VoteHub user who has the link (also people outside the organization) | MVP |
| VH-AUD-005 | **Public anonymous link** | anyone with the link, no account (paid tiers, VH-LIC-007) | MVP |
| VH-AUD-006 | **Groups** inside an organization (e.g. "Engineering") | members of the selected groups | Later |

| Id | Requirement | Priority |
|----|-------------|----------|
| VH-AUD-010 | For VH-AUD-001/002/003 the eligible count is known and turnout is shown. | MVP |
| VH-AUD-011 | Each survey has a shareable link; ineligible visitors see a clear "you're not eligible" page without the survey content. | MVP |
| VH-AUD-012 | Admins can notify the audience by email on publish and send a reminder to members who haven't voted (identified and anonymous-to-admins modes only; the reminder never reveals who has voted to the admin). | Next |

### 4.4 Voting rules

| Id | Requirement | Priority |
|----|-------------|----------|
| VH-VOT-001 | **One ballot per voter per survey.** For signed-in voters this is enforced by user id; for public anonymous links, by a best-effort device token plus rate limits (VH-VOT-030). | MVP |
| VH-VOT-002 | A ballot is accepted only while the survey is `open` and the voter is eligible at submission time. | MVP |
| VH-VOT-003 | All required questions must be answered; answers are validated against the question settings. | MVP |
| VH-VOT-004 | **Change vote**: per survey, the admin allows or forbids changing a ballot until the survey closes. Default: allowed. | MVP |
| VH-VOT-005 | After submitting, the voter sees a confirmation and, in anonymous modes, a **receipt code** that proves their ballot was counted without revealing its content to anyone else. | Next |
| VH-VOT-006 | Voters can save progress on long surveys and resume later (signed-in only). | Later |
| VH-VOT-007 | Minimum turnout (quorum): results are marked "quorum not reached" when turnout is below the threshold at close. | Later |
| VH-VOT-030 | Public anonymous links are protected by per-IP and per-survey rate limits and a challenge on suspicious bursts; admins see a "public link — duplicate votes possible" notice. | MVP |

### 4.5 Anonymity modes

| Id | Mode | Admin sees who voted? | Admin sees what each person voted? | Tier |
|----|------|------------------------|--------------------------------------|------|
| VH-ANO-001 | **Identified** | yes | yes (per-voter answers, export) | all |
| VH-ANO-002 | **Anonymous** (signed-in voters) | yes — participation only, for turnout and reminders | **no**, never | Town Hall, Referendum |
| VH-ANO-003 | **Public anonymous** (no account) | no | no | Town Hall, Referendum |

| Id | Requirement | Priority |
|----|-------------|----------|
| VH-ANO-010 | In anonymous modes, ballots must be stored so that no API, export, log, or operator tool can link a ballot to a user. Participation and ballot are stored separately, without a shared key or correlatable timestamps. | MVP |
| VH-ANO-011 | The anonymity mode is shown to voters before they start, in plain words ("Your name is not stored with your answers"). | MVP |
| VH-ANO-012 | The anonymity mode cannot be changed after publishing. | MVP |
| VH-ANO-013 | Small-group protection: in anonymous modes, breakdowns and results are hidden until at least *k* ballots (default 3) exist, so a single vote cannot be inferred. | Next |
| VH-ANO-014 | Free-text answers in anonymous modes carry a warning that wording may identify the author. | Next |

### 4.6 Results visibility

| Id | Setting | Voters see results… | Priority |
|----|---------|---------------------|----------|
| VH-RES-001 | **Admins only** | never | MVP |
| VH-RES-002 | **After voting** | live, right after casting their own ballot | MVP |
| VH-RES-003 | **After close** | once the survey is closed | MVP |
| VH-RES-004 | **Always** | live, even before voting | Next |

| Id | Requirement | Priority |
|----|-------------|----------|
| VH-RES-010 | Voters see aggregates only (counts, percentages, averages), never other voters' identities or individual ballots. | MVP |
| VH-RES-011 | The visibility setting can be made *more* open at any time and *less* open only before the survey opens. | MVP |
| VH-RES-012 | Results are frozen into a snapshot at close. | MVP |

---

## 5. Panels

All four panels live in one web app. A user sees the panels their role allows; the
switcher hides the others.

### 5.1 Survey panel (taking a survey) — `/vote/:surveyId`

| Id | Requirement | Priority |
|----|-------------|----------|
| VH-SP-001 | Intro screen: title, description, organization, number of questions, end time, anonymity mode, results visibility. | MVP |
| VH-SP-002 | Question flow: one question per screen on mobile, all-on-one-page option on desktop; progress indicator; back/next. | MVP |
| VH-SP-003 | Review screen with all answers before submit. | MVP |
| VH-SP-004 | Confirmation screen; receipt code in anonymous modes (VH-VOT-005); link to results if visible. | MVP |
| VH-SP-005 | States: not yet open (countdown), closed (with results if visible), already voted (with change-vote if allowed), not eligible, voter limit reached, sign-in required. | MVP |
| VH-SP-006 | Works without an account for public anonymous links; otherwise redirects to sign-in / sign-up and back. | MVP |
| VH-SP-007 | Fully usable with keyboard and screen reader; works on 360-px-wide screens. | MVP |

### 5.2 User panel — `/me`

| Id | Requirement | Priority |
|----|-------------|----------|
| VH-UP-001 | **For you**: open surveys I'm eligible for and haven't voted in, across all my organizations, sorted by end time. | MVP |
| VH-UP-002 | **My votes**: surveys I've voted in (title, organization, date, status). For identified and anonymous-to-admins surveys I see my own answers; for public anonymous ballots I see nothing stored server-side beyond the receipt I kept. | MVP |
| VH-UP-003 | **Results** for any survey I voted in, when its visibility setting allows. | MVP |
| VH-UP-004 | **My organizations**: list with role and kind; switch organization; leave an organization (not as its last owner). | MVP |
| VH-UP-005 | **Profile**: name, email, password, linked sign-in providers, notification preferences. | MVP |
| VH-UP-006 | Export my data / delete my account (§10.3). | Next |

### 5.3 Tenant admin panel — `/org`

| Id | Requirement | Priority |
|----|-------------|----------|
| VH-TA-001 | **Surveys list**: filter by status, search by title, sort; quick actions (open, duplicate, close, archive); active-slot indicator ("1 of 2 active surveys"). | MVP |
| VH-TA-002 | **Survey builder**: questions and options, settings (schedule, audience, anonymity, visibility, change vote), live preview as a voter, publish with validation messages. Paid-only settings are visible but locked with an upgrade hint on the free tier. | MVP |
| VH-TA-003 | **Survey dashboard**: ballots cast, turnout (when known), votes over time (line), per-question charts (bar for choice, distribution for rating, NPS gauge, ranking table), "time to vote" median. Auto-refreshes while open. | MVP |
| VH-TA-004 | Breakdown by sub-organization for identified surveys whose audience includes descendants. | Next |
| VH-TA-005 | **Export**: CSV of aggregates (all modes); CSV of per-voter answers (identified mode only). | Next |
| VH-TA-006 | **Organization overview dashboard**: active surveys, ballots this month, average turnout, top surveys, voter usage against the plan. | MVP |
| VH-TA-007 | **Members**: list with role, joined date, direct or inherited; change role (owner/admin); remove member. | MVP |
| VH-TA-008 | **Invitations**: invite by email (one or many) as `admin` or `member`; list pending; change role; resend; revoke. | MVP |
| VH-TA-009 | **Sub-organizations**: create child organizations, see the tree, step into a child (owners/admins inherit their role). | MVP |
| VH-TA-010 | **License & usage** (owners and admins see; owners change): current plan, limits, usage per metric, plan comparison, upgrade/downgrade. | MVP |
| VH-TA-011 | **Organization settings**: name, default survey settings (visibility, change vote), branding (logo, color) on the survey panel. | Next |
| VH-TA-012 | Organization audit log: who published, closed, changed settings, invited, changed roles. | Next |

### 5.4 System admin panel — `/system`

Only members of the root organization with a platform role can open it.

| Id | Requirement | Roles | Priority |
|----|-------------|-------|----------|
| VH-SA-001 | **Overview**: tenants, users, surveys (active / total), ballots per day (chart), sign-ups per day, tenants per plan. | all platform roles | MVP |
| VH-SA-002 | **Tenant search** by name, id, owner email, plan, status, created date; result shows plan, members, active surveys, usage. | all | MVP |
| VH-SA-003 | **Tenant detail**: organization tree, members (names, emails, roles), plan, terms and overrides, quota usage per metric with history charts, surveys list (metadata only), audit trail. | all | MVP |
| VH-SA-004 | **User search** by name, email, id; user detail: organizations and roles, sign-in methods, last sign-in, created date. | all | MVP |
| VH-SA-005 | **Survey search** across tenants by title, id, tenant, status, mode, date; survey detail: metadata, settings, ballots over time (chart), turnout, voter count against the limit. Never answers of identified ballots, never anything that links anonymous ballots to users. | all | MVP |
| VH-SA-006 | **Change plan** of a tenant, including non-self-service plans; **set overrides** (per-account limits and features) with a reason. | `platform_owner`, `platform_admin`, `platform_billing` | MVP |
| VH-SA-007 | **Suspend / reactivate** a tenant (members can sign in but surveys are read-only and closed to voting) with a reason. | `platform_owner`, `platform_admin` | Next |
| VH-SA-008 | **User actions**: disable / enable a user, force sign-out, resend verification, trigger password reset. | `platform_owner`, `platform_admin`, `platform_support` (reset only) | Next |
| VH-SA-009 | **Break-glass access**: step into a tenant as a read-only observer for support, with a mandatory reason and time limit (≤ 60 min); the tenant's owners are notified and the access appears in both audit logs. Shows what the tenant's admins see (identified results included), never anonymous-ballot links. | `platform_owner`, `platform_admin` | Next |
| VH-SA-010 | **Platform operators**: invite operators to the root organization and assign platform roles. | `platform_owner` | MVP |
| VH-SA-011 | **Platform audit log**: every operator action (search excluded), filterable, exportable. | all (read) | MVP |
| VH-SA-012 | Catalog view: the active plan catalog (read-only; edited in configuration). | all | Next |

Platform roles:

| Role | Can |
|------|-----|
| `platform_owner` | everything, including managing operators |
| `platform_admin` | everything except managing operators |
| `platform_support` | read everything the panel shows; password-reset trigger |
| `platform_billing` | read; change plans and overrides |

| Id | Requirement | Priority |
|----|-------------|----------|
| VH-SA-020 | The first `platform_owner` is created at first start from deployment configuration; later operators are invited from the panel. | MVP |
| VH-SA-021 | Operators sign in with the same sign-in page as everyone else; the root organization appears in their organization switcher and opens `/system`. | MVP |
| VH-SA-022 | Operators have no access to tenant data through tenant APIs by virtue of their platform role; cross-tenant reads go only through the system admin API. | MVP |
| VH-SA-023 | Operator accounts must use a strong password and (Next) two-factor authentication. | MVP / Next |

---

## 6. Identity and access

### 6.1 Sign-up and sign-in

| Id | Requirement | Priority |
|----|-------------|----------|
| VH-ID-001 | Sign up with email + password (minimum length 12; checked against common-password list). | MVP |
| VH-ID-002 | Sign in with GitHub and Google (each configurable; buttons hidden when not configured). Accounts are linked by provider subject, then by verified email. | MVP |
| VH-ID-003 | A self-registered user gets a **personal organization** ("⟨name⟩'s workspace") as owner and lands there. | MVP |
| VH-ID-004 | A user who signs up through an invitation joins the inviting organization with the invited role and gets no personal organization. | MVP |
| VH-ID-005 | Deployment setting to disable self-registration (invite-only). | MVP |
| VH-ID-006 | Email verification for password sign-ups; password reset by email. | Next |
| VH-ID-007 | Sessions last 30 days, sliding; sign out ends the session everywhere it is used. | MVP |
| VH-ID-008 | Sign-in attempts are rate limited; unknown emails and wrong passwords answer alike. | MVP |
| VH-ID-009 | Two-factor authentication (TOTP). | Next |

### 6.2 Organizations and membership

| Id | Requirement | Priority |
|----|-------------|----------|
| VH-ORG-001 | A user can belong to many organizations and acts in one at a time; switching is one click and applies to all browser tabs. | MVP |
| VH-ORG-002 | A user can open a tab pinned to another organization (the tab shows a banner and a "Leave" action). | Next |
| VH-ORG-003 | Users can create organizations (`team` kind); the creator becomes owner. | MVP |
| VH-ORG-004 | Owners and admins can create child organizations up to 5 levels deep. Owners/admins of a parent have the same role in every descendant; plain members of a parent get nothing in children. | MVP |
| VH-ORG-005 | Organizations the user cannot access are never disclosed (not-found, not forbidden). | MVP |
| VH-ORG-006 | Rename an organization; delete an organization with no active surveys (soft delete, 30-day restore). | Next |
| VH-ORG-007 | Transfer ownership; an organization always has at least one owner. | Next |

### 6.3 Invitations

| Id | Requirement | Priority |
|----|-------------|----------|
| VH-INV-001 | Owners and admins invite by email as `admin` or `member` (ownership is never granted by invitation). | MVP |
| VH-INV-002 | The invitation link works for new users (sign up through it) and existing users (accept while signed in); the email must match. | MVP |
| VH-INV-003 | Links are single-use and expire after 7 days; pending invitations can be resent, re-roled, or revoked. | MVP |
| VH-INV-004 | A pending invitation holds a member seat when a member limit applies. | MVP |
| VH-INV-005 | Bulk invite (paste list or CSV upload). | Next |
| VH-INV-006 | Join link for an organization (anyone with the link joins as member; can be disabled). | Later |

### 6.4 Authorization summary

| Action | member | admin | owner |
|--------|:------:|:-----:|:-----:|
| See organization, members, eligible surveys; vote | ✓ | ✓ | ✓ |
| See results per visibility rule | ✓ | ✓ | ✓ |
| Create / edit / publish / close / delete surveys; see dashboards | | ✓ | ✓ |
| Invite, change pending invitation role, revoke | | ✓ | ✓ |
| Change member roles (up to own role), remove members | | ✓ | ✓ |
| Create child organizations | | ✓ | ✓ |
| See license & usage | | ✓ | ✓ |
| Change plan, transfer ownership, delete organization | | | ✓ |

| Id | Requirement | Priority |
|----|-------------|----------|
| VH-AZ-001 | Every business record belongs to exactly one organization; every query is filtered by the organizations the caller may access. | MVP |
| VH-AZ-002 | Admins of a parent organization see the surveys and dashboards of its descendants (inherited role); child organizations do not see the parent's surveys unless they are in the audience. | MVP |
| VH-AZ-003 | Optional finer survey roles: a member allowed to create surveys ("survey author") without full admin rights. | Later |

---

## 7. Notifications

| Id | Requirement | Priority |
|----|-------------|----------|
| VH-NOT-001 | Emails: invitation, (Next) verification and password reset. | MVP |
| VH-NOT-002 | Emails: survey published to my audience, reminder before close, results available. Each can be turned off per user. | Next |
| VH-NOT-003 | In-app: badge on "For you" with the count of open surveys awaiting my vote. | MVP |
| VH-NOT-004 | Owners notified on break-glass access and on reaching 80% / 100% of a plan limit. | Next |

---

## 8. Multi-tenancy

| Id | Requirement | Priority |
|----|-------------|----------|
| VH-MT-001 | **Tenant = organization.** All organizations form one tree under the root organization. | MVP |
| VH-MT-002 | Top-level organizations are isolation barriers: neither siblings nor the root see into them through tenant APIs. | MVP |
| VH-MT-003 | An **account** is a top-level organization plus its descendants; plan and quotas apply per account; usage of children counts towards the account. | MVP |
| VH-MT-004 | Platform operators reach tenant data only through the system admin API (§5.4), which applies its own role checks and audit. | MVP |

---

## 9. Licensing

### 9.1 Tiers

| | **Show of Hands** | **Town Hall** | **Referendum** |
|---|---|---|---|
| Plan id | `show_of_hands` | `town_hall` | `referendum` |
| Positioning | Try it with your team | For departments and associations | For companies and large communities |
| Voters per survey | **25** | **200** | **10,000** |
| Active surveys (per account) | **1** | **2** | **10** |
| Anonymous polls (VH-ANO-002/003) | — | ✓ | ✓ |
| Organizations per account | 1 | 5 | 25 |
| Members per organization | 25 | 200 | 10,000 |
| Self-service switch | default | ✓ | ✓ |
| List price | $0 | TBD | TBD |

Members-per-organization and organizations-per-account are proposed values (open
question Q4) and keep the catalog consistent: a free organization cannot hold more
members than can vote in one survey.

An operator can also give any account custom limits and features (overrides), which is
how an *Enterprise* deal is served.

### 9.2 Metrics and features

| Metric / feature | Kind | Counted when | Released when |
|------------------|------|--------------|---------------|
| `active_surveys` | allocation, per account | a survey is published (scheduled or open) | it is closed or unpublished |
| `voters_per_survey` | allocation, per survey | a distinct voter casts the first ballot in that survey | never (a changed vote doesn't count again) |
| `organizations` | allocation, per account | an organization is created | it is deleted |
| `members_per_organization` | allocation, per organization | a member joins or an invitation is sent | member removed / invitation revoked or expired |
| `anonymous_polls` | feature | checked when publishing a survey in an anonymous mode | — |

### 9.3 Behaviour

| Id | Requirement | Priority |
|----|-------------|----------|
| VH-LIC-001 | New accounts start on Show of Hands. | MVP |
| VH-LIC-002 | Owners switch between self-service plans at any time without payment (no billing in the first release). | MVP |
| VH-LIC-003 | An account's limits are a snapshot of its plan taken when the plan was assigned, plus operator overrides; editing the catalog never changes existing accounts until they switch plans. | MVP |
| VH-LIC-004 | Publishing beyond `active_surveys` is refused with a message naming the limit and an upgrade link. | MVP |
| VH-LIC-005 | Inviting beyond `members_per_organization` or creating beyond `organizations` is refused the same way. | MVP |
| VH-LIC-006 | When a survey reaches `voters_per_survey`, it stays open for voters who already voted (to change their vote) but refuses new voters with a clear message; admins see a "limit reached" banner. The limit is fixed for a survey at publish time (later upgrades raise it for open surveys too). | MVP |
| VH-LIC-007 | Anonymous modes are locked in the builder on plans without `anonymous_polls`. | MVP |
| VH-LIC-008 | **Downgrades are never blocked** and never delete data. Over-limit usage stays; new allocations are refused until usage is back under the limit. Open surveys keep running under their publish-time voter limit; anonymous surveys already published keep running until they close. | MVP |
| VH-LIC-009 | Limit checks fail closed: if the licensing service is unavailable, the operation that needs a check fails with a retryable error. | MVP |
| VH-LIC-010 | The License page shows plan, limits, usage per metric, exceeded metrics, a plan comparison, and "custom" marks on overridden values. | MVP |
| VH-LIC-011 | A user may own at most 3 free accounts (personal workspace included). | MVP |
| VH-LIC-012 | Usage events are kept as an append-only ledger (feed for future billing). | MVP |
| VH-LIC-013 | Billing: payment collection, invoices, trials. | Later |

---

## 10. Non-functional requirements

### 10.1 Security and privacy

| Id | Requirement |
|----|-------------|
| VH-NFR-SEC-001 | Passwords hashed with Argon2id; tokens are opaque random values stored only as digests; tokens never logged. |
| VH-NFR-SEC-002 | TLS everywhere outside local development. |
| VH-NFR-SEC-003 | Anonymous ballots: no user id, session id, IP, user agent, or exact-time correlation stored with the ballot (VH-ANO-010); verified by automated tests and a security review before release. |
| VH-NFR-SEC-004 | Tenant isolation verified by automated tests for every API (org A can never read or change org B's data). |
| VH-NFR-SEC-005 | All operator actions and all security-relevant tenant actions are audited (who, what, when, from where, reason). Audit logs are append-only. |
| VH-NFR-SEC-006 | OWASP ASVS level 2 as the baseline for web and API. |

### 10.2 Performance and scale (first release targets)

| Id | Requirement |
|----|-------------|
| VH-NFR-PERF-001 | Cast a ballot: p95 < 300 ms server time. |
| VH-NFR-PERF-002 | One survey receives 10,000 ballots within 10 minutes without errors; dashboard stays under 2 s to load and refreshes within 10 s of new ballots. |
| VH-NFR-PERF-003 | System admin searches answer in < 1 s for 100k tenants / 1M users. |
| VH-NFR-PERF-004 | Survey panel first load < 2 s on a mid-range phone over 4G. |

### 10.3 Data and compliance

| Id | Requirement |
|----|-------------|
| VH-NFR-DATA-001 | GDPR: users can export their data and delete their account. Deleting an account removes identity data; identified ballots are anonymized (kept as counts); anonymous ballots are unaffected. |
| VH-NFR-DATA-002 | Daily backups, 30-day retention, tested restore. |
| VH-NFR-DATA-003 | Closed survey data is kept until the organization deletes it; deleted organizations are purged after 30 days. |

### 10.4 Usability and accessibility

| Id | Requirement |
|----|-------------|
| VH-NFR-UX-001 | WCAG 2.1 AA for all panels; the survey panel is fully keyboard and screen-reader operable. |
| VH-NFR-UX-002 | Responsive from 360 px; survey panel designed mobile-first. |
| VH-NFR-UX-003 | English first; all UI strings externalized for translation; dates and numbers localized. |
| VH-NFR-UX-004 | Light and dark themes. |

### 10.5 Operations

| Id | Requirement |
|----|-------------|
| VH-NFR-OPS-001 | Runs with `docker compose up` (PostgreSQL, backend, frontend) on a single machine. |
| VH-NFR-OPS-002 | Health and readiness endpoints; structured logs; traces and metrics exportable via OpenTelemetry. |
| VH-NFR-OPS-003 | Configuration per environment in files plus environment variables for secrets. |
| VH-NFR-OPS-004 | Public REST API documented by OpenAPI, served at `/cf/docs`. |

---

## 11. Release scope

### 11.1 Mock release (plan phase 6)

A clickable demo against real backend APIs where they exist:

* **Real**: sign-up / sign-in (password, OAuth when configured), personal and team
  organizations, sub-organizations, members, invitations, roles, organization switching,
  License page with the three tiers, root organization with the first operator, system
  admin tenant and user search and tenant detail.
* **Mocked (badged `MOCK`)**: survey builder, survey panel, voting, my votes, dashboards,
  survey search and charts in the system admin panel.

### 11.2 MVP (plan phases 7–8)

Everything marked **MVP** in this document, with no mocks left.

### 11.3 Next / Later

Everything marked **Next** and **Later**, prioritized after MVP feedback.

---

## 12. Success metrics

| Metric | Target (first 6 months after MVP) |
|--------|-----------------------------------|
| Activation: new accounts that publish a survey within 24 h | ≥ 40% |
| Time from sign-up to first published survey (median) | ≤ 5 min |
| Average turnout on organization-audience surveys | ≥ 50% |
| Free → paid conversion (accounts active > 30 days) | ≥ 4% |
| Weekly active voters | growth tracked; no target yet |
| Cross-tenant data incidents; anonymity breaches | 0 |

---

## 13. Assumptions

Defaults taken to keep this document consistent; each can be revisited in review.

1. **Voters** are counted per survey (distinct people or anonymous guests casting a first
   ballot), not per account or per month.
2. **Active surveys** include scheduled ones.
3. **Both anonymous modes** (anonymous-to-admins and public links) are paid features.
4. **Quotas are per account**: surveys and organizations of child organizations count
   towards the top-level organization's plan.
5. Platform operators never see anonymous-ballot links; under break-glass they see what
   the tenant's admins see.

## 14. Open questions

| # | Question | Owner | Needed by |
|---|----------|-------|-----------|
| Q1 | Prices of Town Hall and Referendum; is Referendum self-service or sales-assisted? | Product | MVP |
| Q2 | Should the voter limit be fixed at publish time, or follow the current plan (immediate effect of upgrade/downgrade on open surveys)? Current proposal: fixed at publish, raised by upgrades. | Product | DESIGN |
| Q3 | Do free accounts get public links that require sign-in (VH-AUD-004)? Current proposal: yes. | Product | MVP |
| Q4 | Final values for `members_per_organization` and `organizations` per tier (§9.1 proposes values). | Product | MVP |
| Q5 | Small-group protection threshold *k* (default 3) — configurable per organization? | Product / Privacy | Next |
| Q6 | Which OAuth providers in MVP (GitHub, Google; Microsoft?) | Product | MVP |
| Q7 | Data residency requirements for EU customers? | Product / Legal | Later |
