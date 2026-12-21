// In-memory mock of the VoteHub gear APIs, called through TanStack Query. When the
// merged OpenAPI from plan phase 5 lands, these functions are replaced by the typed
// client (openapi-fetch) with MSW handlers behind it, per gear (`VITE_API_<GEAR>`).

import { elections, groups, participations, results, tenants, users } from "./data"
import type { Answers, Election, Group, Participation, Tenant, User, VotingView } from "./types"

const latency = () => new Promise((r) => setTimeout(r, 180 + Math.random() * 220))

async function respond<T>(value: T): Promise<T> {
  await latency()
  return structuredClone(value)
}

export function tenantById(id: string): Tenant | undefined {
  return tenants.find((t) => t.id === id)
}

/** The tenant and its ancestors, root first. */
export function tenantPath(id: string): Tenant[] {
  const path: Tenant[] = []
  let t = tenantById(id)
  while (t) {
    path.unshift(t)
    t = t.parentId ? tenantById(t.parentId) : undefined
  }
  return path
}

export function groupById(id: string): Group | undefined {
  return groups.find((g) => g.id === id)
}

export function userById(id: string): User | undefined {
  return users.find((u) => u.id === id)
}

/** PRD VH-ROLE-001: the voter role and membership in a group the election was sent to. */
function isEligible(user: User, e: Election) {
  const voter = user.roles.some((r) => r.role === "voter")
  return voter && e.groupIds.some((g) => user.groupIds.includes(g))
}

// Ballots cast in the mock survive a reload for the browser session, so the demo can
// show "already voted" after a refresh. A new tab starts from the seed again.
const CASTS_KEY = "votehub.mock.casts"
type Cast = { userId: string; participation: Participation }

function loadCasts(): Cast[] {
  try {
    return JSON.parse(sessionStorage.getItem(CASTS_KEY) ?? "[]") as Cast[]
  } catch {
    return []
  }
}

function applyCast({ userId, participation }: Cast) {
  const e = elections.find((x) => x.id === participation.electionId)
  if (e) e.votedCount += 1
  ;(participations[userId] ??= []).unshift(participation)
}

loadCasts().forEach(applyCast)

/** The top-level account (university) a tenant belongs to. */
function accountOf(tenantId: string): string | undefined {
  return tenantPath(tenantId).find((t) => t.kind === "university")?.id
}

function receipt(): string {
  const alphabet = "ABCDEFGHJKLMNPQRSTUVWXYZ23456789"
  const block = () => Array.from({ length: 4 }, () => alphabet[Math.floor(Math.random() * alphabet.length)]).join("")
  return `VH-${block()}-${block()}-${block()}`
}

/** A problem-details error (RFC 9457), as the canonical errors of the gears return it. */
export class ApiError extends Error {
  readonly status: number
  constructor(status: number, title: string) {
    super(title)
    this.status = status
  }
}

export const api = {
  me: (userId: string) => respond(userById(userId) ?? null),

  /** Elections sent to the user's groups that they can see (not drafts). */
  myElections: (userId: string) => {
    const user = userById(userId)
    if (!user) return respond([] as Election[])
    return respond(elections.filter((e) => e.status !== "draft" && isEligible(user, e)))
  },

  myParticipations: (userId: string) => respond(participations[userId] ?? []),

  /** Released results of elections the user was eligible for. */
  myResults: (userId: string) => {
    const user = userById(userId)
    if (!user) return respond([])
    const visible = elections.filter((e) => e.status === "released" && isEligible(user, e))
    return respond(
      results.flatMap((result) => {
        const election = visible.find((e) => e.id === result.electionId)
        return election ? [{ result, election }] : []
      }),
    )
  },

  /** Election Manager `get_for_voting` joined with Ballot Box participation (DESIGN §7). */
  votingView: (userId: string, electionId: string): Promise<VotingView> => {
    const user = userById(userId)
    const e = elections.find((x) => x.id === electionId)
    // Another account's election, or a draft, is indistinguishable from a missing one.
    if (!user || !e || e.status === "draft" || accountOf(e.tenantId) !== accountOf(user.tenantId)) {
      return respond({ state: "not_found" })
    }
    const participation = (participations[userId] ?? []).find((p) => p.electionId === electionId)
    const result = results.find((r) => r.electionId === electionId)
    if (e.status === "released") return respond({ state: "released", election: e, participation, result })
    if (!isEligible(user, e)) return respond({ state: "not_eligible", election: e })
    if (participation) return respond({ state: "already_voted", election: e, participation })
    if (e.status === "scheduled") return respond({ state: "not_yet_open", election: e })
    if (e.status === "closed") return respond({ state: "closed", election: e })
    if (e.voterLimit !== undefined && e.votedCount >= e.voterLimit) return respond({ state: "voter_limit", election: e })
    return respond({ state: "ready", election: e })
  },

  /** Ballot Box `cast`: one ballot per voter; secret ballots keep no answers with the participation. */
  cast: async (userId: string, electionId: string, answers: Answers): Promise<Participation> => {
    await new Promise((r) => setTimeout(r, 900))
    const view = await api.votingView(userId, electionId)
    if (view.state === "already_voted") throw new ApiError(409, "You have already voted in this election")
    if (view.state !== "ready" || !view.election) throw new ApiError(403, "This election is not accepting your ballot")
    const p: Participation = {
      electionId,
      votedAt: new Date().toISOString(),
      receipt: receipt(),
      answers: view.election.secrecy === "open" ? answers : undefined,
    }
    const cast: Cast = { userId, participation: p }
    applyCast(cast)
    sessionStorage.setItem(CASTS_KEY, JSON.stringify([...loadCasts(), cast]))
    return structuredClone(p)
  },

  groups: (ids: string[]) => respond(groups.filter((g) => ids.includes(g.id))),
}
