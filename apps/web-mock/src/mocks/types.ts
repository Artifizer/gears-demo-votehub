// Shapes used by the mock. They follow DESIGN §7. Live calls use
// the types generated from the OpenAPI document (src/api/schema.d.ts).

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
