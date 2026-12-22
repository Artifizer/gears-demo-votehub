// Seed data for the Vote Admin panel: plans, collections, the user directory, webhooks
// and audit records. In live mode users, groups, faculties, roles and the plan are
// real platform data (src/api); the rest stays mocked until phase 7.

import { users } from "./data"
import { ELECTION_EVENT, type ElectionEventName } from "./gts"
import type { PlanId, Role, User } from "./types"

const HOUR = 3_600_000
const DAY = 24 * HOUR
const now = Date.now()
const at = (offsetMs: number) => new Date(now + offsetMs).toISOString()

export interface Plan {
  id: PlanId
  name: string
  price: number
  votersPerElection: number
  activeElections: number
  secretBallots: boolean
  tagline: string
}

export const plans: Plan[] = [
  { id: "show_of_hands", name: "Show of Hands", price: 0, votersPerElection: 25, activeElections: 1, secretBallots: false, tagline: "For clubs and small committees" },
  { id: "town_hall", name: "Town Hall", price: 49, votersPerElection: 200, activeElections: 2, secretBallots: true, tagline: "For departments and societies" },
  { id: "referendum", name: "Referendum", price: 299, votersPerElection: 10_000, activeElections: 10, secretBallots: true, tagline: "For whole universities" },
]

export interface Collection {
  id: string
  name: string
  tenantId: string
  description?: string
  managerIds: string[]
}

export const collections: Collection[] = [
  { id: "c-councils", name: "Faculty councils", tenantId: "northbridge", description: "Faculty council and board elections", managerIds: ["u-daniel"] },
  { id: "c-union", name: "Student union", tenantId: "northbridge", description: "Student Union officers and representatives", managerIds: ["u-daniel"] },
  { id: "c-services", name: "Campus services", tenantId: "northbridge", description: "Consultations on libraries, food, transport and sustainability", managerIds: [] },
  { id: "c-staff", name: "Staff", tenantId: "northbridge", description: "Staff consultations", managerIds: [] },
  { id: "c-societies", name: "Societies", tenantId: "southgate", description: "Student society boards", managerIds: [] },
]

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

const FIRST = ["Aisha", "Ben", "Chloe", "Diego", "Emma", "Farah", "George", "Hana", "Ivan", "Jade", "Kofi", "Lina", "Marco", "Nadia", "Oscar", "Paula", "Quinn", "Rosa", "Sven", "Tara", "Umar", "Vera", "Wei", "Yara", "Zane", "Alma", "Bruno", "Clara"]
const LAST = ["Ahmed", "Brooks", "Costa", "Dubois", "Evans", "Fischer", "Garcia", "Hughes", "Ito", "Jensen", "Kowalski", "Larsen", "Moreau", "Novak", "Okoye", "Petrov", "Quinn", "Rossi", "Silva", "Torres", "Ueda", "Vargas", "Weber", "Xu", "Young", "Zimmer", "Abbott", "Banerjee"]
const FACULTIES = ["nb-eng", "nb-arts", "nb-sci", "northbridge"]
const GROUP_FOR: Record<string, string[]> = {
  "nb-eng": ["g-eng-students", "g-nb-students"],
  "nb-arts": ["g-arts-students", "g-nb-students"],
  "nb-sci": ["g-nb-students"],
  northbridge: ["g-nb-staff"],
}

function fromPersona(u: User): DirectoryUser {
  return {
    id: u.id,
    name: u.name,
    email: u.email,
    tenantId: u.tenantId,
    status: "active",
    roles: [...new Set(u.roles.map((r) => r.role))],
    groupIds: u.groupIds,
    lastSignIn: u.lastSignIn,
  }
}

export const directory: DirectoryUser[] = [
  ...users.filter((u) => u.tenantId !== "root").map(fromPersona),
  ...FIRST.map((first, i) => {
    const last = LAST[(i * 7) % LAST.length]
    const tenantId = FACULTIES[i % FACULTIES.length]
    const status: DirectoryUser["status"] = i % 11 === 5 ? "invited" : i % 13 === 7 ? "disabled" : "active"
    const roles: Role[] = i === 3 ? ["observer", "voter"] : i === 9 ? ["election_manager"] : ["voter"]
    return {
      id: `u-gen-${i}`,
      name: `${first} ${last}`,
      email: `${first}.${last}`.toLowerCase() + "@northbridge.edu",
      tenantId,
      status,
      roles,
      groupIds: GROUP_FOR[tenantId],
      lastSignIn: status === "active" ? at(-((i * 37) % 200) * HOUR) : undefined,
    }
  }),
  ...["Lea Brandt", "Omar Haddad", "Ines Duarte"].map((name, i) => ({
    id: `u-sg-${i}`,
    name,
    email: name.toLowerCase().replace(" ", ".") + "@southgate.ac",
    tenantId: i === 0 ? "southgate" : "sg-law",
    status: "active" as const,
    roles: ["voter"] as Role[],
    groupIds: i === 0 ? ["g-sg-students"] : ["g-sg-law", "g-sg-students"],
    lastSignIn: at(-(i + 1) * DAY),
  })),
]

/** Role assignments made to groups (users' own come from the directory). */
export interface GroupRoleAssignment {
  groupId: string
  role: Role
  tenantId: string
}

export const groupRoles: GroupRoleAssignment[] = [
  { groupId: "g-nb-students", role: "voter", tenantId: "northbridge" },
  { groupId: "g-eng-students", role: "voter", tenantId: "nb-eng" },
  { groupId: "g-nb-staff", role: "voter", tenantId: "northbridge" },
  { groupId: "g-nb-council", role: "observer", tenantId: "northbridge" },
  { groupId: "g-sg-students", role: "voter", tenantId: "southgate" },
]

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

export const webhooks: Webhook[] = [
  {
    id: "wh-portal",
    tenantId: "northbridge",
    name: "Student portal",
    url: "https://portal.northbridge.edu/hooks/votehub",
    events: ["results.released", "election.opened"],
    enabled: true,
    credentialRef: "credstore://northbridge/webhooks/portal",
    createdAt: at(-60 * DAY),
  },
  {
    id: "wh-archive",
    tenantId: "northbridge",
    name: "Records archive",
    url: "https://archive.northbridge.edu/api/v2/ingest",
    events: ["results.released", "election.closed"],
    enabled: true,
    credentialRef: "credstore://northbridge/webhooks/archive",
    createdAt: at(-45 * DAY),
  },
]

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

export const deliveries: Delivery[] = [
  { id: "d-1", webhookId: "wh-portal", event: "election.opened", electionId: "eng-council-2027", status: 200, outcome: "delivered", attempts: 1, durationMs: 142, at: at(-3 * DAY) },
  { id: "d-2", webhookId: "wh-portal", event: "election.opened", electionId: "library-hours", status: 200, outcome: "delivered", attempts: 1, durationMs: 98, at: at(-1 * DAY) },
  { id: "d-3", webhookId: "wh-archive", event: "election.closed", electionId: "night-shuttle", status: 503, outcome: "failed", attempts: 3, durationMs: 5012, at: at(-1 * DAY + 2 * HOUR) },
  { id: "d-4", webhookId: "wh-archive", event: "election.closed", electionId: "night-shuttle", status: 200, outcome: "delivered", attempts: 4, durationMs: 311, at: at(-1 * DAY + 3 * HOUR) },
  { id: "d-5", webhookId: "wh-portal", event: "results.released", electionId: "cafeteria-menu", status: 200, outcome: "delivered", attempts: 1, durationMs: 120, at: at(-13 * DAY) },
  { id: "d-6", webhookId: "wh-archive", event: "results.released", electionId: "cafeteria-menu", status: 200, outcome: "delivered", attempts: 1, durationMs: 205, at: at(-13 * DAY) },
  { id: "d-7", webhookId: "wh-portal", event: "results.released", electionId: "su-president-2026", status: 200, outcome: "delivered", attempts: 1, durationMs: 133, at: at(-32 * DAY) },
]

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

const EV = (name: ElectionEventName) => ELECTION_EVENT[name]

export const audit: AuditRecord[] = [
  { id: "a-1", at: at(-25 * 60_000), actorId: "u-daniel", tenantId: "nb-eng", action: "Viewed live dashboard", target: "Engineering Faculty Council 2027" },
  { id: "a-2", at: at(-1 * DAY), actorId: "u-daniel", tenantId: "northbridge", action: "Closed election", eventType: EV("closed"), target: "Night shuttle routes" },
  { id: "a-3", at: at(-1 * DAY + 5 * 60_000), actorId: "system", tenantId: "northbridge", action: "Reconciled totals", eventType: EV("reconciled"), target: "Night shuttle routes", detail: "1,502 ballots = 1,502 participations" },
  { id: "a-4", at: at(-1 * DAY - 2 * HOUR), actorId: "u-daniel", tenantId: "northbridge", action: "Opened election", eventType: EV("opened"), target: "Library opening hours" },
  { id: "a-5", at: at(-2 * DAY), actorId: "u-priya", tenantId: "northbridge", action: "Assigned role", target: "Daniel Okafor", detail: "election_manager · Faculty councils, Student union" },
  { id: "a-6", at: at(-3 * DAY), actorId: "u-daniel", tenantId: "nb-eng", action: "Opened election", eventType: EV("opened"), target: "Engineering Faculty Council 2027", detail: "Snapshot frozen: 412 voters" },
  { id: "a-7", at: at(-4 * DAY), actorId: "u-priya", tenantId: "northbridge", action: "Created group", target: "Student council" },
  { id: "a-8", at: at(-5 * DAY), actorId: "u-priya", tenantId: "northbridge", action: "Updated webhook", target: "Records archive", detail: "Events: results.released, election.closed" },
  { id: "a-9", at: at(-6 * DAY), actorId: "u-priya", tenantId: "northbridge", action: "Invited user", target: "aisha.ahmed@northbridge.edu" },
  { id: "a-10", at: at(-13 * DAY), actorId: "u-daniel", tenantId: "northbridge", action: "Released results", eventType: EV("released"), target: "Cafeteria menu refresh" },
  { id: "a-11", at: at(-20 * DAY), actorId: "u-priya", tenantId: "northbridge", action: "Changed plan", target: "Northbridge University", detail: "Town Hall → Referendum" },
  { id: "a-12", at: at(-32 * DAY), actorId: "u-daniel", tenantId: "northbridge", action: "Released results", eventType: EV("released"), target: "Student Union President 2026" },
]

/** Ballots per day over the last 30 days, for the overview chart. */
export const ballotsPerDay = Array.from({ length: 30 }, (_, i) => {
  const d = new Date(now - (29 - i) * DAY)
  const weekday = d.getDay() !== 0 && d.getDay() !== 6
  const base = i > 25 ? 620 : i > 18 ? 240 : i > 8 ? 120 : 60
  const wobble = Math.round(Math.abs(Math.sin(i * 1.7)) * base * 0.35)
  return { day: d.toISOString().slice(0, 10), ballots: Math.round((weekday ? base : base * 0.55) + wobble) }
})
