// In-memory mock of the APIs behind the Vote Admin panel: Election Manager, Results
// Engine and Notification Manager in mock mode. Users, groups, units, roles and the
// plan come from the server unless their gear is mocked (src/api/admin.ts).

import {
  audit,
  collections,
  deliveries,
  directory,
  groupRoles,
  plans,
  webhooks,
  type AuditRecord,
  type Collection,
  type DirectoryUser,
  type Plan,
  type Webhook,
  type WebhookEvent,
} from "./admin-data"
import { ApiError, tenantPath } from "./api"
import { ELECTION_EVENT, type ElectionEventName } from "./gts"
import { elections, groups, results, tenants, users } from "./data"
import { liveSnapshot } from "./live"
import type { Election, ElectionResult, Group, PlanId, Role, Tenant } from "./types"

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

const GITHUB_MEMBERS: Omit<GithubMember, "status">[] = [
  { login: "ada-byte", firstName: "Ada", lastName: "Okafor", email: "ada.okafor@example.org" },
  { login: "mkoval", firstName: "Marko", lastName: "Koval", email: "marko.koval@example.org" },
  { login: "quietfox", firstName: "quietfox", lastName: "quietfox" },
]
const githubTenants = new Map<string, string>()

const latency = () => new Promise((r) => setTimeout(r, 150 + Math.random() * 200))
async function respond<T>(value: T): Promise<T> {
  await latency()
  return structuredClone(value)
}

/** The tenant and all its descendants, in whatever order the tenants are listed. */
export function subtree(tenantId: string): string[] {
  const out = [tenantId]
  for (const id of out) for (const t of tenants) if (t.parentId === id && !out.includes(t.id)) out.push(t.id)
  return out
}

/** The account (top-level organization) of a tenant, or the highest tenant above it that the user can see. */
export function accountOf(tenantId: string): Tenant | undefined {
  const path = tenantPath(tenantId)
  return path.find((t) => t.kind === "organization") ?? path.find((t) => t.kind === "unit")
}

export function planOf(tenantId: string): Plan {
  const id = accountOf(tenantId)?.plan ?? "show_of_hands"
  return plans.find((p) => p.id === id) ?? plans[0]
}

const ACTIVE = new Set(["scheduled", "open"])

export function activeCount(accountId: string) {
  const ids = subtree(accountId)
  return elections.filter((e) => ids.includes(e.tenantId) && ACTIVE.has(e.status)).length
}

export function memberCount(groupIds: string[]) {
  // Nested groups are contained in their parents; count each person once.
  const roots = groupIds.filter((id) => {
    const g = groups.find((x) => x.id === id)
    return !(g?.parentId && groupIds.includes(g.parentId))
  })
  return roots.reduce((s, id) => s + (groups.find((g) => g.id === id)?.memberCount ?? 0), 0)
}

export interface Reconciliation {
  ballots: number
  participations: number
  matched: boolean
  quorumReached: boolean
  turnoutPercent: number
}

export function reconciliation(e: Election): Reconciliation {
  const turnoutPercent = e.eligibleCount ? (e.votedCount / e.eligibleCount) * 100 : 0
  return {
    ballots: e.votedCount,
    participations: e.votedCount,
    matched: true,
    quorumReached: turnoutPercent >= e.quorumPercent,
    turnoutPercent,
  }
}

function record(actorId: string, tenantId: string, action: string, target: string, detail?: string, eventType?: string) {
  audit.unshift({ id: `a-${Date.now()}`, at: new Date().toISOString(), actorId, tenantId, action, target, detail, eventType })
}

function canSeeAll(roles: Role[]) {
  return roles.some((r) => r === "tenant_admin" || r === "observer" || r === "auditor")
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

export type AdminApi = typeof adminApi

/** The shortest signing secret Notification Manager takes. */
export const SECRET_LENGTH = 16

export type NewWebhook = Pick<Webhook, "name" | "url" | "events" | "tenantId"> & { secret: string }

export const adminApi = {
  elections: (orgId: string, userId: string) => {
    const user = users.find((u) => u.id === userId)
    const roles = user?.roles.map((r) => r.role) ?? []
    const scoped = user?.roles.flatMap((r) => r.collections ?? []) ?? []
    const unscoped = user?.roles.some((r) => r.role === "election_manager" && !r.collections)
    const ids = subtree(orgId)
    return respond(
      elections.filter((e) => ids.includes(e.tenantId) && (canSeeAll(roles) || unscoped || scoped.includes(e.collection))),
    )
  },

  election: (id: string): Promise<Election | null> => {
    const e = elections.find((x) => x.id === id)
    return respond(e ? { ...e, collectionId: collections.find((c) => c.name === e.collection)?.id } : null)
  },

  saveElection: async (userId: string, input: ElectionInput, id?: string) => {
    await latency()
    const eligibleCount = memberCount(input.groupIds)
    const plan = planOf(input.tenantId)
    if (eligibleCount > plan.votersPerElection) {
      throw new ApiError(402, `${plan.name} allows ${plan.votersPerElection} voters per activity`)
    }
    if (input.secrecy === "secret" && !plan.secretBallots) throw new ApiError(402, `Secret ballots need a paid plan`)
    const existing = id ? elections.find((e) => e.id === id) : undefined
    const collection = collections.find((c) => c.id === input.collectionId)?.name ?? existing?.collection ?? "General"
    if (existing) {
      Object.assign(existing, input, { eligibleCount, collection })
      record(userId, input.tenantId, "Updated election", input.title)
      return structuredClone(existing)
    }
    const e: Election = {
      ...input,
      collection,
      id: input.title.toLowerCase().replace(/[^a-z0-9]+/g, "-").slice(0, 40) + "-" + Date.now().toString(36).slice(-4),
      status: "draft",
      eligibleCount,
      votedCount: 0,
    }
    elections.push(e)
    record(userId, input.tenantId, "Created election", e.title)
    return structuredClone(e)
  },

  transition: async (userId: string, id: string, action: ElectionAction) => {
    await latency()
    const e = elections.find((x) => x.id === id)
    if (!e) throw new ApiError(404, "Activity not found")
    const account = accountOf(e.tenantId)
    const plan = planOf(e.tenantId)
    const ev = (n: ElectionEventName) => ELECTION_EVENT[n]
    switch (action) {
      case "duplicate": {
        const copy: Election = { ...structuredClone(e), id: `${e.id}-copy-${Date.now().toString(36).slice(-4)}`, title: `${e.title} (copy)`, status: "draft", votedCount: 0 }
        elections.push(copy)
        record(userId, e.tenantId, "Duplicated election", e.title)
        return structuredClone(copy)
      }
      case "schedule":
      case "open": {
        if (account && !ACTIVE.has(e.status) && activeCount(account.id) >= plan.activeElections) {
          throw new ApiError(402, `${plan.name} allows ${plan.activeElections} active ${plan.activeElections > 1 ? "activities" : "activity"}`)
        }
        if (e.groupIds.length === 0) throw new ApiError(422, "Send the activity to at least one group first")
        if (action === "open") {
          e.status = "open"
          e.opensAt = new Date().toISOString()
          record(userId, e.tenantId, "Opened election", e.title, `Snapshot frozen: ${e.eligibleCount} voters`, ev("opened"))
        } else {
          e.status = "scheduled"
          record(userId, e.tenantId, "Scheduled election", e.title, undefined, ev("scheduled"))
        }
        break
      }
      case "unschedule":
        e.status = "draft"
        record(userId, e.tenantId, "Unscheduled election", e.title)
        break
      case "close":
        e.status = "closed"
        e.closesAt = new Date().toISOString()
        record(userId, e.tenantId, "Closed election", e.title, undefined, ev("closed"))
        record("system", e.tenantId, "Reconciled totals", e.title, `${e.votedCount} ballots = ${e.votedCount} participations`, ev("reconciled"))
        break
      case "release": {
        e.status = "released"
        if (!results.some((r) => r.electionId === e.id)) results.push(resultFor(e))
        record(userId, e.tenantId, "Released results", e.title, undefined, ev("released"))
        for (const w of webhooks.filter((w) => w.enabled && w.events.includes("results.released") && subtree(w.tenantId).includes(e.tenantId))) {
          deliveries.unshift({ id: `d-${Date.now()}-${w.id}`, webhookId: w.id, event: "results.released", electionId: e.id, status: 200, outcome: "delivered", attempts: 1, durationMs: 90 + Math.round(Math.random() * 120), at: new Date().toISOString() })
        }
        break
      }
    }
    return structuredClone(e)
  },

  collections: (orgId: string): Promise<CollectionRow[]> => {
    const acc = accountOf(orgId)?.id ?? orgId
    return respond(
      collections
        .filter((c) => subtree(acc).includes(c.tenantId))
        .map(({ managerIds, ...c }) => ({
          ...c,
          managers: managerIds.map((id) => ({ id, name: users.find((u) => u.id === id)?.name ?? directory.find((u) => u.id === id)?.name ?? id, kind: "user" as const })),
          electionCount: elections.filter((e) => e.collection === c.name && subtree(acc).includes(e.tenantId)).length,
        })),
    )
  },
  createCollection: async (userId: string, c: Pick<Collection, "name" | "tenantId">) => {
    await latency()
    collections.push({ ...c, managerIds: [], id: `c-${Date.now()}` })
    record(userId, c.tenantId, "Created collection", c.name)
  },
  renameCollection: async (id: string, name: string) => {
    await latency()
    const c = collections.find((x) => x.id === id)
    if (!c) return
    for (const e of elections) if (e.collection === c.name) e.collection = name
    c.name = name
  },
  removeCollection: async (id: string) => {
    await latency()
    const c = collections.find((x) => x.id === id)
    if (elections.some((e) => e.collection === c?.name)) throw new ApiError(409, "The collection has elections")
    collections.splice(0, collections.length, ...collections.filter((x) => x.id !== id))
  },

  users: (orgId: string) => respond(directory.filter((u) => subtree(orgId).includes(u.tenantId))),
  invite: async (userId: string, u: { name: string; email: string; tenantId: string; role: Role }) => {
    await latency()
    if (directory.some((d) => d.email === u.email)) throw new ApiError(409, "A user with this email already exists")
    directory.unshift({ id: `u-${Date.now()}`, name: u.name, email: u.email, tenantId: u.tenantId, status: "invited", roles: [u.role], groupIds: [] })
    record(userId, u.tenantId, "Invited user", u.email)
  },
  importFromGithub: async (_userId: string, input: { tenantId: string; organization: string; team?: string; token: string }): Promise<GithubImport> => {
    const members = GITHUB_MEMBERS.map((m) => ({ ...m, status: directory.some((d) => d.email === m.email) ? ("member" as const) : ("uninvited" as const) }))
    const id = `gh-${Date.now()}`
    githubTenants.set(id, input.tenantId)
    return respond({ id, members, truncated: false })
  },
  inviteFromGithub: async (userId: string, importId: string, input: { people: GithubInvitee[]; role: Role }): Promise<GithubInvitationResult[]> => {
    await latency()
    const tenantId = githubTenants.get(importId)
    if (!tenantId) throw new ApiError(404, "This import has expired. Read the members again")
    return input.people.map((p, i) => {
      if (directory.some((d) => d.email === p.email)) return { login: p.login, status: "already_registered", githubLinked: false }
      directory.unshift({ id: `u-${Date.now()}-${i}`, name: `${p.firstName} ${p.lastName}`, email: p.email, tenantId, status: "invited", roles: [input.role], groupIds: [] })
      record(userId, tenantId, "Invited user", p.email)
      return { login: p.login, status: "invited", githubLinked: GITHUB_MEMBERS.some((m) => m.login === p.login && m.email === p.email) }
    })
  },
  setUserStatus: async (actorId: string, id: string, status: DirectoryUser["status"]) => {
    await latency()
    const u = directory.find((d) => d.id === id)
    if (u) {
      u.status = status
      record(actorId, u.tenantId, status === "disabled" ? "Disabled user" : "Enabled user", u.name)
    }
  },

  removeUser: async (actorId: string, id: string) => {
    await latency()
    const index = directory.findIndex((d) => d.id === id)
    if (index < 0) return
    const [gone] = directory.splice(index, 1)
    record(actorId, gone.tenantId, "Removed user", gone.name)
  },

  groups: (orgId: string) => respond(groups.filter((g) => subtree(accountOf(orgId)?.id ?? orgId).includes(g.tenantId))),
  groupMembers: (groupId: string): Promise<GroupMember[]> =>
    respond(directory.filter((u) => u.groupIds.includes(groupId)).map((u) => ({ ...u, direct: true }))),
  addMember: async (groupId: string, userId: string) => {
    await latency()
    const u = directory.find((d) => d.id === userId)
    const g = groups.find((x) => x.id === groupId)
    if (!u || !g || u.groupIds.includes(groupId)) return
    u.groupIds.push(groupId)
    g.memberCount += 1
  },
  removeMember: async (groupId: string, userId: string) => {
    await latency()
    const u = directory.find((d) => d.id === userId)
    const g = groups.find((x) => x.id === groupId)
    if (!u || !g) return
    u.groupIds = u.groupIds.filter((id) => id !== groupId)
    g.memberCount -= 1
  },
  createGroup: async (userId: string, g: Omit<Group, "id" | "memberCount">) => {
    await latency()
    groups.push({ ...g, id: `g-${Date.now()}`, memberCount: 0 })
    record(userId, g.tenantId, "Created group", g.name)
  },

  units: (accountId: string) =>
    respond(
      tenants
        .filter((t) => subtree(accountId).includes(t.id))
        .map((t) => ({
          ...t,
          users: directory.filter((u) => u.tenantId === t.id).length,
          elections: elections.filter((e) => e.tenantId === t.id).length,
          groups: groups.filter((g) => g.tenantId === t.id).length,
        })),
    ),
  createUnit: async (userId: string, parentId: string, name: string) => {
    await latency()
    tenants.push({ id: `t-${Date.now()}`, name, kind: "unit", parentId })
    record(userId, parentId, "Created unit", name)
  },

  roleAssignments: (orgId: string): Promise<AssignmentRow[]> => {
    const ids = subtree(accountOf(orgId)?.id ?? orgId)
    const direct = directory
      .filter((u) => ids.includes(u.tenantId))
      .flatMap((u) => {
        const persona = users.find((p) => p.id === u.id)
        if (persona) {
          return persona.roles
            .filter((r) => !r.viaGroupId)
            .map((r) => ({ kind: "user" as const, principalId: u.id, principal: u.name, role: r.role, tenantId: r.tenantId, collections: r.collections }))
        }
        return u.roles
          .filter((r) => r !== "voter")
          .map((role) => ({ kind: "user" as const, principalId: u.id, principal: u.name, role, tenantId: u.tenantId, collections: undefined as string[] | undefined }))
      })
    const viaGroups = groupRoles
      .filter((g) => ids.includes(g.tenantId))
      .map((g) => ({ kind: "group" as const, principalId: g.groupId, principal: groups.find((x) => x.id === g.groupId)?.name ?? g.groupId, role: g.role, tenantId: g.tenantId, collections: undefined as string[] | undefined }))
    return respond([...viaGroups, ...direct])
  },
  assignRole: async (actorId: string, a: { kind: "user" | "group"; principalId: string; role: Role; tenantId: string; collectionId?: string }) => {
    await latency()
    collections.find((c) => c.id === a.collectionId)?.managerIds.push(a.principalId)
    if (a.kind === "group") groupRoles.push({ groupId: a.principalId, role: a.role, tenantId: a.tenantId })
    else directory.find((u) => u.id === a.principalId)?.roles.push(a.role)
    record(actorId, a.tenantId, "Assigned role", a.principalId, a.role)
  },

  revokeRole: async (id: string): Promise<void> => {
    await latency()
    throw new ApiError(404, `Role assignment ${id} not found`)
  },

  license: (orgId: string) => {
    const account = accountOf(orgId)
    const plan = planOf(orgId)
    const ids = account ? subtree(account.id) : [orgId]
    const own = elections.filter((e) => ids.includes(e.tenantId))
    return respond({
      account,
      plan,
      plans,
      usage: {
        activeElections: own.filter((e) => ACTIVE.has(e.status)).length,
        largestElection: Math.max(0, ...own.filter((e) => ACTIVE.has(e.status)).map((e) => e.eligibleCount)),
        secretElections: own.filter((e) => e.secrecy === "secret" && ACTIVE.has(e.status)).length,
        ballotsThisMonth: own.reduce((s, e) => s + e.votedCount, 0),
      },
    })
  },
  changePlan: async (actorId: string, accountId: string, planId: PlanId) => {
    await latency()
    const t = tenants.find((x) => x.id === accountId)
    const from = plans.find((p) => p.id === t?.plan)?.name
    if (t) t.plan = planId
    record(actorId, accountId, "Changed plan", t?.name ?? accountId, `${from} → ${plans.find((p) => p.id === planId)?.name}`)
  },

  webhooks: (orgId: string) => respond(webhooks.filter((w) => w.tenantId === (accountOf(orgId)?.id ?? orgId))),
  deliveries: (orgId: string) => {
    const ids = webhooks.filter((w) => w.tenantId === (accountOf(orgId)?.id ?? orgId)).map((w) => w.id)
    return respond(deliveries.filter((d) => ids.includes(d.webhookId)))
  },
  createWebhook: async (actorId: string, { secret, ...w }: NewWebhook) => {
    await latency()
    if (secret.length < SECRET_LENGTH) throw new ApiError(400, `The secret needs ${SECRET_LENGTH} characters`)
    const id = `wh-${Date.now()}`
    webhooks.push({ ...w, id, enabled: true, createdAt: new Date().toISOString(), credentialRef: `credstore://${w.tenantId}/webhooks/${id}` })
    record(actorId, w.tenantId, "Created webhook", w.name, w.events.join(", "))
  },
  setWebhookEnabled: async (id: string, enabled: boolean) => {
    await latency()
    const w = webhooks.find((x) => x.id === id)
    if (w) w.enabled = enabled
  },
  rotateWebhook: async (id: string, secret: string) => {
    await latency()
    if (!webhooks.some((w) => w.id === id) || secret.length < SECRET_LENGTH) throw new ApiError(400, "The secret was not changed")
  },
  removeWebhook: async (id: string) => {
    await latency()
    webhooks.splice(0, webhooks.length, ...webhooks.filter((w) => w.id !== id))
  },
  testWebhook: async (id: string) => {
    await new Promise((r) => setTimeout(r, 700))
    const ok = Math.random() > 0.2
    deliveries.unshift({ id: `d-${Date.now()}`, webhookId: id, event: "results.released" as WebhookEvent, electionId: "test", status: ok ? 200 : 502, outcome: ok ? "delivered" : "failed", attempts: 1, durationMs: 80 + Math.round(Math.random() * 300), at: new Date().toISOString() })
    return deliveries[0]
  },

  audit: (orgId: string) => respond(audit.filter((a) => subtree(accountOf(orgId)?.id ?? orgId).includes(a.tenantId)) as AuditRecord[]),
}

/** Results Engine output on release, from the live tallies (open) or a sealed count (secret). */
function resultFor(e: Election): ElectionResult {
  const live = liveSnapshot(e.id)
  return {
    electionId: e.id,
    releasedAt: new Date().toISOString(),
    turnout: e.votedCount,
    quorumReached: reconciliation(e).quorumReached,
    questions: e.questions.map((q) => {
      const counts = live?.tallies?.[q.id] ?? Object.fromEntries(q.options.map((o, i) => [o.id, Math.round(e.votedCount / (i + 2))]))
      return q.method === "rating"
        ? { questionId: q.id, tallies: [], averages: q.options.map((o, i) => ({ optionId: o.id, average: 3 + ((i * 7) % 20) / 10 })) }
        : { questionId: q.id, tallies: q.options.map((o) => ({ optionId: o.id, count: counts[o.id] ?? 0 })) }
    }),
  }
}
