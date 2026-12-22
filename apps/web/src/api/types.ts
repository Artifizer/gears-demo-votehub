// Shapes the screens use (DESIGN §7). The modules next to this one make them from the types
// generated from the OpenAPI document (./schema.d.ts); the mocks make them from demo data.

export type TenantKind = "root" | "organization" | "unit"
export type PlanId = "show_of_hands" | "town_hall" | "referendum"

export interface Tenant {
  id: string
  name: string
  kind: TenantKind
  parentId?: string
  plan?: PlanId
}

export type Role =
  | "voter"
  | "election_manager"
  | "tenant_admin"
  | "observer"
  | "auditor"
  | "product_admin"
  | "product_support"

export interface RoleAssignment {
  role: Role
  tenantId: string
  /** Set when the role comes from a group rather than a direct assignment. */
  viaGroupId?: string
  /** Election collections an election manager is limited to; all of the tenant when absent. */
  collections?: string[]
  collectionIds?: string[]
}

export interface Group {
  id: string
  name: string
  tenantId: string
  parentId?: string
  memberCount: number
}

export interface User {
  id: string
  name: string
  email: string
  tenantId: string
  title: string
  groupIds: string[]
  roles: RoleAssignment[]
  signInMethods: ("password" | "github" | "google")[]
  lastSignIn: string
}

export type ElectionStatus = "draft" | "scheduled" | "open" | "closed" | "released"
/** It chooses the words and the defaults of a draft, never a rule (ADR-0019). */
export type ElectionKind = "election" | "poll" | "survey"
export type Secrecy = "open" | "secret"
export type VotingMethod = "single" | "multiple" | "rating"

export interface Option {
  id: string
  label: string
  description?: string
}

export interface Question {
  id: string
  title: string
  /** Longer text under the title, in Markdown. */
  description?: string
  method: VotingMethod
  options: Option[]
  /** Voters may leave it out. */
  optional?: boolean
  /** Multiple choice: the fewest options a voter must pick; one when absent. */
  minChoices?: number
  /** Multiple choice: the most options a voter may pick. */
  maxChoices?: number
  /** Rating: the top of the 1..N scale. */
  scale?: number
}

export interface Election {
  id: string
  title: string
  description: string
  tenantId: string
  /** The name of its collection; empty when the reader may not see collections. */
  collection: string
  collectionId?: string
  kind: ElectionKind
  status: ElectionStatus
  opensAt: string
  closesAt: string
  secrecy: Secrecy
  resultsVisibility: "after_release" | "live"
  questions: Question[]
  groupIds: string[]
  eligibleCount: number
  votedCount: number
  quorumPercent: number
  /** Licence cap on voters for this election (PRD §10); ballots stop once it is reached. */
  voterLimit?: number
}

export interface Participation {
  electionId: string
  /** A time, or only the day of a secret ballot (`2027-01-31`). */
  votedAt: string
  receipt: string
  /** Open ballots only: per question, the chosen option ids or a rating per option. */
  answers?: Record<string, string[] | Record<string, number>>
}

export interface QuestionResult {
  questionId: string
  tallies: { optionId: string; count: number }[]
  /** Rating questions: mean score per option. */
  averages?: { optionId: string; average: number }[]
}

export interface ElectionResult {
  electionId: string
  /** Missing while only those who run the election see the results. */
  releasedAt?: string
  turnout: number
  /** Voters in the snapshot. */
  eligible?: number
  /** The tallies are held back: too few secret ballots to keep them secret. */
  suppressed?: boolean
  quorumReached: boolean
  questions: QuestionResult[]
}

/** What the Voting panel shows for an election (`get_for_voting`, PRD VH-SP-005). */
export type VotingState =
  | "ready"
  | "already_voted"
  | "not_yet_open"
  | "closed"
  | "released"
  | "not_eligible"
  | "voter_limit"
  | "not_found"

export interface VotingView {
  state: VotingState
  election?: Election
  participation?: Participation
  result?: ElectionResult
}

export type Answers = Record<string, string[] | Record<string, number>>

export interface Plan {
  id: PlanId
  name: string
  price: number
  votersPerElection: number
  activeElections: number
  secretBallots: boolean
  tagline: string
}

/** A directory entry as Account Management lists it. */
export interface DirectoryUser {
  id: string
  name: string
  email: string
  tenantId: string
  status: "active" | "invited" | "disabled"
  roles: Role[]
  groupIds: string[]
  lastSignIn?: string
}

export type WebhookEvent = "election.opened" | "election.closed" | "results.released"

export interface Webhook {
  id: string
  tenantId: string
  name: string
  url: string
  events: WebhookEvent[]
  enabled: boolean
  /** Reference to the secret in CredStore; the value is never returned. */
  credentialRef: string
  createdAt: string
}

export interface Delivery {
  id: string
  webhookId: string
  /** Its name when the event happened, where the server remembers it. */
  webhook?: string
  event: WebhookEvent
  /** The election, or "test" for a delivery an admin asked for. */
  electionId: string
  /** What the endpoint answered last: an HTTP status, or why there was no answer. */
  status: number | string
  outcome: "pending" | "delivered" | "failed"
  attempts: number
  durationMs?: number
  at: string
}

export interface AuditRecord {
  id: string
  at: string
  actorId: string
  tenantId: string
  action: string
  /** GTS event type for lifecycle events. */
  eventType?: string
  target: string
  detail?: string
}

export interface LiveState {
  seq: number
  votedCount: number
  eligibleCount: number
  series: { t: number; voted: number }[]
  /** Open ballots only: question id → option id → count. Secret elections stream turnout only. */
  tallies?: Record<string, Record<string, number>>
}

export interface GithubMember {
  login: string
  firstName: string
  lastName: string
  /** Missing for the many people who hide it. */
  email?: string
  status: "uninvited" | "member"
}

export interface GithubImport {
  id: string
  members: GithubMember[]
  /** There are more members than an import reads. */
  truncated: boolean
}

export type GithubInvitee = Pick<GithubMember, "login" | "firstName" | "lastName"> & { email: string }

export interface GithubInvitationResult {
  login: string
  status: "invited" | "already_registered" | "failed"
  /** Their GitHub account already opens the new user. */
  githubLinked: boolean
}

export type ElectionAction = "open" | "close" | "release" | "duplicate" | "schedule" | "unschedule"

export type ElectionInput = Pick<
  Election,
  "title" | "kind" | "description" | "tenantId" | "collectionId" | "opensAt" | "closesAt" | "secrecy" | "resultsVisibility" | "questions" | "groupIds" | "quorumPercent"
>

/** A group member; `direct` is false when the membership comes from a nested group. */
export type GroupMember = DirectoryUser & { direct: boolean }

export interface AssignmentRow {
  /** Present when the assignment can be removed. */
  id?: string
  kind: "user" | "group"
  principalId: string
  principal: string
  role: Role
  tenantId: string
  /** The one election collection a manager's role is limited to. */
  collectionId?: string
  collections?: string[]
}

/** An election collection with who is limited to it. */
export interface CollectionRow {
  id: string
  name: string
  tenantId: string
  description?: string
  managers: { id: string; name: string; kind: "user" | "group"; assignmentId?: string }[]
  electionCount: number
}

export type NewWebhook = Pick<Webhook, "name" | "url" | "events" | "tenantId"> & { secret: string }

export type Row = Record<string, unknown> & { id: string }

export type ResourceKey = "tenants" | "users" | "elections" | "collections" | "licenses" | "webhooks"

export interface ProductAuditRecord {
  id: string
  at: string
  actorId: string
  resource: ResourceKey
  resourceId: string
  label: string
  action: string
  changes: { field: string; from: unknown; to: unknown }[]
  reason: string
  /** Why the gear refused the change. */
  error?: string
}

type NewUser = { name: string; email: string; tenantId: string; role: Role }

/** What the Vote Admin screens call. The first parameter of a change is who makes it. */
export interface AdminApi {
  elections: (orgId: string, userId: string) => Promise<Election[]>
  election: (id: string) => Promise<Election | null>
  saveElection: (userId: string, input: ElectionInput, id?: string) => Promise<Election>
  transition: (userId: string, id: string, action: ElectionAction) => Promise<Election>
  collections: (orgId: string) => Promise<CollectionRow[]>
  createCollection: (userId: string, c: { name: string; tenantId: string }) => Promise<void>
  renameCollection: (id: string, name: string) => Promise<void>
  removeCollection: (id: string) => Promise<void>
  users: (orgId: string) => Promise<DirectoryUser[]>
  removeUser: (actorId: string, id: string) => Promise<void>
  invite: (userId: string, u: NewUser) => Promise<void>
  importFromGithub: (userId: string, input: { tenantId: string; organization: string; team?: string; token: string }) => Promise<GithubImport>
  inviteFromGithub: (userId: string, importId: string, input: { people: GithubInvitee[]; role: Role }) => Promise<GithubInvitationResult[]>
  groups: (orgId: string) => Promise<Group[]>
  groupMembers: (groupId: string) => Promise<GroupMember[]>
  addMember: (groupId: string, userId: string) => Promise<void>
  removeMember: (groupId: string, userId: string) => Promise<void>
  createGroup: (userId: string, g: Omit<Group, "id" | "memberCount">) => Promise<void>
  units: (accountId: string) => Promise<(Tenant & { users: number; elections: number; groups: number })[]>
  createUnit: (userId: string, parentId: string, name: string) => Promise<void>
  roleAssignments: (orgId: string) => Promise<AssignmentRow[]>
  assignRole: (actorId: string, a: { kind: "user" | "group"; principalId: string; role: Role; tenantId: string; collectionId?: string }) => Promise<void>
  revokeRole: (id: string) => Promise<void>
  license: (orgId: string) => Promise<License>
  changePlan: (actorId: string, accountId: string, planId: PlanId) => Promise<void>
  webhooks: (orgId: string) => Promise<Webhook[]>
  deliveries: (orgId: string) => Promise<Delivery[]>
  createWebhook: (actorId: string, w: NewWebhook) => Promise<void>
  setWebhookEnabled: (id: string, enabled: boolean) => Promise<void>
  rotateWebhook: (id: string, secret: string) => Promise<void>
  removeWebhook: (id: string) => Promise<void>
  testWebhook: (id: string) => Promise<Delivery>
}

/** The plan of an account and how much of it is used. */
export interface License {
  account?: Tenant
  plan: Plan
  plans: Plan[]
  usage: { activeElections: number; largestElection: number; secretElections: number; ballotsThisMonth: number }
}

/** What the Product Admin screens call. */
export interface ProductApi {
  list: (resource: ResourceKey) => Promise<Row[]>
  get: (resource: ResourceKey, id: string) => Promise<Row | null>
  update: (actorId: string, resource: ResourceKey, row: Row, patch: Record<string, unknown>, reason: string) => Promise<void>
  changePlan: (actorId: string, row: Row, planId: PlanId, limits: { votersPerElection?: number; activeElections?: number }, reason: string) => Promise<void>
  audit: () => Promise<ProductAuditRecord[]>
  history: (resource: ResourceKey, id: string) => Promise<ProductAuditRecord[]>
  overview: () => Promise<{
    tenants: number
    units: number
    users: number
    electionsActive: number
    electionsTotal: number
    perPlan: { plan: string; accounts: number }[]
    series: { day: string; ballots: number; signups: number }[]
  }>
}
