// Mock of the Product Admin API (PRD §5.4, DESIGN §13): the only cross-tenant API. Each
// gear registers its resources through `AdminResourcesV1`; this file plays all of them.
// Secrets and ballot choices never leave it.

import { accountOf, activeCount, planOf, subtree } from "./admin-api"
import { collections, directory, plans, webhooks, type Plan } from "./admin-data"
import { ApiError, tenantById } from "./api"
import { elections, groups, tenants, users } from "./data"
import type { PlanId } from "./types"

const DAY = 86_400_000
const now = Date.now()
const at = (offset: number) => new Date(now + offset).toISOString()
const latency = () => new Promise((r) => setTimeout(r, 150 + Math.random() * 200))
async function respond<T>(v: T): Promise<T> {
  await latency()
  return structuredClone(v)
}

export type Row = Record<string, unknown> & { id: string }
export type ResourceKey = "tenants" | "users" | "elections" | "collections" | "licenses" | "webhooks"

/** Per-tenant metadata kept by Account Management that the demo seed lacks. */
const tenantMeta: Record<string, { status: "active" | "suspended"; createdAt: string; contactEmail: string; notes: string; users?: number; elections?: number }> = {
  northbridge: { status: "active", createdAt: at(-420 * DAY), contactEmail: "it-admin@northbridge.edu", notes: "" },
  southgate: { status: "active", createdAt: at(-95 * DAY), contactEmail: "registrar@southgate.ac", notes: "Evaluating Town Hall" },
  harbor: { status: "active", createdAt: at(-300 * DAY), contactEmail: "ops@harbor-tech.edu", notes: "", users: 6120, elections: 41 },
  eastfield: { status: "active", createdAt: at(-60 * DAY), contactEmail: "studentlife@eastfield.edu", notes: "", users: 812, elections: 7 },
  westmoor: { status: "active", createdAt: at(-150 * DAY), contactEmail: "governance@westmoor.ac", notes: "", users: 1490, elections: 12 },
  lakeside: { status: "active", createdAt: at(-12 * DAY), contactEmail: "office@lakeside.academy", notes: "", users: 23, elections: 1 },
  pinecrest: { status: "suspended", createdAt: at(-200 * DAY), contactEmail: "admin@pinecrest.cc", notes: "Suspended at the customer's request", users: 18, elections: 2 },
}

/** Per-account overrides of plan limits (VH-SA-006). */
const overrides: Record<string, Partial<Pick<Plan, "votersPerElection" | "activeElections">>> = {
  harbor: { activeElections: 15 },
}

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

/** The shortest reason Product Admin takes. */
export const REASON_LENGTH = 10

export const productAudit: ProductAuditRecord[] = [
  {
    id: "pa-1",
    at: at(-20 * DAY),
    actorId: "u-admin",
    resource: "licenses",
    resourceId: "northbridge",
    label: "Northbridge University",
    action: "Changed plan",
    changes: [{ field: "plan", from: "Town Hall", to: "Referendum" }],
    reason: "Customer upgraded by purchase order PO-2291",
  },
  {
    id: "pa-2",
    at: at(-9 * DAY),
    actorId: "u-admin",
    resource: "licenses",
    resourceId: "harbor",
    label: "Harbor Institute of Technology",
    action: "Set override",
    changes: [{ field: "activeElections", from: 10, to: 15 }],
    reason: "Exam-period peak agreed with account manager",
  },
  {
    id: "pa-3",
    at: at(-3 * DAY),
    actorId: "u-admin",
    resource: "tenants",
    resourceId: "southgate",
    label: "Southgate University",
    action: "Edited metadata",
    changes: [{ field: "contactEmail", from: "it@southgate.ac", to: "registrar@southgate.ac" }],
    reason: "Support ticket #4471: new primary contact",
  },
]

function effectivePlan(accountId: string) {
  const base = planOf(accountId)
  return { ...base, ...overrides[accountId] }
}

function tenantRow(id: string): Row | undefined {
  const t = tenantById(id)
  if (!t || t.kind === "root") return undefined
  const account = accountOf(id)
  const meta = tenantMeta[account?.id ?? id] ?? tenantMeta.northbridge
  const ids = subtree(id)
  const ownUsers = directory.filter((u) => ids.includes(u.tenantId)).length
  const ownElections = elections.filter((e) => ids.includes(e.tenantId))
  return {
    id: t.id,
    name: t.name,
    kind: t.kind,
    parent: t.parentId ? tenantById(t.parentId)?.name : "—",
    plan: t.kind === "organization" ? planOf(t.id).name : "inherits",
    status: meta.status,
    users: t.kind === "organization" && meta.users ? meta.users : ownUsers,
    elections: t.kind === "organization" && meta.elections ? meta.elections : ownElections.length,
    activeElections: ownElections.filter((e) => e.status === "open" || e.status === "scheduled").length,
    createdAt: meta.createdAt,
    contactEmail: t.kind === "organization" ? meta.contactEmail : "",
    notes: t.kind === "organization" ? meta.notes : "",
  }
}

function userRow(id: string): Row | undefined {
  const d = directory.find((u) => u.id === id)
  const p = users.find((u) => u.id === id)
  const base = d ?? (p && { id: p.id, name: p.name, email: p.email, tenantId: p.tenantId, status: "active" as const, roles: [...new Set(p.roles.map((r) => r.role))], groupIds: p.groupIds, lastSignIn: p.lastSignIn })
  if (!base) return undefined
  return {
    id: base.id,
    name: base.name,
    username: base.email.split("@")[0],
    email: base.email,
    tenant: tenantById(base.tenantId)?.name,
    tenantId: base.tenantId,
    title: p?.title ?? "",
    status: base.status,
    roles: base.roles,
    groups: base.groupIds.map((g) => groups.find((x) => x.id === g)?.name ?? g),
    signInMethods: p?.signInMethods ?? ["password"],
    lastSignIn: base.lastSignIn ?? "",
    password: "secret",
  }
}

function electionRow(id: string): Row | undefined {
  const e = elections.find((x) => x.id === id)
  if (!e) return undefined
  return {
    id: e.id,
    title: e.title,
    description: e.description,
    tenant: tenantById(e.tenantId)?.name,
    tenantId: e.tenantId,
    account: accountOf(e.tenantId)?.name,
    collection: e.collection,
    kind: e.kind,
    status: e.status,
    secrecy: e.secrecy,
    opensAt: e.opensAt,
    closesAt: e.closesAt,
    eligible: e.eligibleCount,
    voted: e.votedCount,
    voterLimit: e.voterLimit ?? effectivePlan(accountOf(e.tenantId)?.id ?? e.tenantId).votersPerElection,
    questions: e.questions.length,
  }
}

function collectionRow(id: string): Row | undefined {
  const c = collections.find((x) => x.id === id)
  if (!c) return undefined
  return {
    id: c.id,
    name: c.name,
    description: c.description,
    tenant: tenantById(c.tenantId)?.name,
    managers: c.managerIds.map((m) => users.find((u) => u.id === m)?.name ?? m),
    elections: elections.filter((e) => e.collection === c.name && subtree(c.tenantId).includes(e.tenantId)).length,
  }
}

function licenseRow(accountId: string): Row | undefined {
  const t = tenantById(accountId)
  if (!t || t.kind !== "organization") return undefined
  const plan = planOf(accountId)
  const eff = effectivePlan(accountId)
  return {
    id: t.id,
    account: t.name,
    plan: plan.id,
    planName: plan.name,
    price: plan.price,
    votersPerElection: eff.votersPerElection,
    activeElections: eff.activeElections,
    secretBallots: plan.secretBallots,
    overridden: Object.keys(overrides[accountId] ?? {}),
    activeUsed: tenantMeta[accountId]?.elections && !["northbridge", "southgate"].includes(accountId) ? Math.min(eff.activeElections, Math.ceil((tenantMeta[accountId]?.elections ?? 0) / 5)) : activeCount(accountId),
  }
}

function webhookRow(id: string): Row | undefined {
  const w = webhooks.find((x) => x.id === id)
  if (!w) return undefined
  return { id: w.id, name: w.name, url: w.url, tenant: tenantById(w.tenantId)?.name, events: w.events, enabled: w.enabled, secret: "secret", createdAt: w.createdAt }
}

const ROWS: Record<ResourceKey, { ids: () => string[]; row: (id: string) => Row | undefined }> = {
  tenants: { ids: () => tenants.filter((t) => t.kind !== "root").map((t) => t.id), row: tenantRow },
  users: { ids: () => [...new Set([...users.map((u) => u.id), ...directory.map((u) => u.id)])], row: userRow },
  elections: { ids: () => elections.map((e) => e.id), row: electionRow },
  collections: { ids: () => collections.map((c) => c.id), row: collectionRow },
  licenses: { ids: () => tenants.filter((t) => t.kind === "organization").map((t) => t.id), row: licenseRow },
  webhooks: { ids: () => webhooks.map((w) => w.id), row: webhookRow },
}

export const productApi = {
  list: (resource: ResourceKey) => respond(ROWS[resource].ids().flatMap((id) => ROWS[resource].row(id) ?? [])),
  get: (resource: ResourceKey, id: string) => respond(ROWS[resource].row(id) ?? null),
  count: (resource: ResourceKey) => ROWS[resource].ids().length,

  /** Edit metadata a gear marks editable (VH-SA-005); always with a reason, always audited. */
  update: async (actorId: string, resource: ResourceKey, { id }: Row, patch: Record<string, unknown>, reason: string) => {
    await latency()
    if (reason.trim().length < REASON_LENGTH) throw new ApiError(422, "Give a reason for the change")
    const before = ROWS[resource].row(id)
    if (!before) throw new ApiError(404, "Not found")
    const changes = Object.entries(patch)
      .filter(([k, v]) => before[k] !== v)
      .map(([field, to]) => ({ field, from: before[field], to }))
    if (changes.length === 0) throw new ApiError(422, "Nothing changed")
    const str = (k: string) => String(patch[k])
    switch (resource) {
      case "tenants": {
        const t = tenantById(id)
        if (t && "name" in patch) t.name = str("name")
        const meta = tenantMeta[accountOf(id)?.id ?? id]
        if (meta && "contactEmail" in patch) meta.contactEmail = str("contactEmail")
        if (meta && "notes" in patch) meta.notes = str("notes")
        break
      }
      case "users": {
        const d = directory.find((u) => u.id === id)
        const p = users.find((u) => u.id === id)
        if ("name" in patch) {
          if (d) d.name = str("name")
          if (p) p.name = str("name")
        }
        if ("title" in patch && p) p.title = str("title")
        break
      }
      case "elections": {
        const e = elections.find((x) => x.id === id)
        if (e && "title" in patch) e.title = str("title")
        if (e && "description" in patch) e.description = str("description")
        break
      }
      case "collections": {
        const c = collections.find((x) => x.id === id)
        if (c && "name" in patch) c.name = str("name")
        if (c && "description" in patch) c.description = str("description")
        break
      }
      case "webhooks": {
        const w = webhooks.find((x) => x.id === id)
        if (w && "enabled" in patch) w.enabled = patch.enabled === true
        break
      }
      case "licenses":
        throw new ApiError(400, "Use Change plan for licences")
    }
    const label = String(before.name ?? before.title ?? before.account ?? id)
    productAudit.unshift({ id: `pa-${Date.now()}`, at: new Date().toISOString(), actorId, resource, resourceId: id, label, action: "Edited metadata", changes, reason })
  },

  /** Change plan and per-account overrides (VH-SA-006). */
  changePlan: async (
    actorId: string,
    { id: accountId }: Row,
    planId: PlanId,
    o: { votersPerElection?: number; activeElections?: number },
    reason: string,
  ) => {
    await latency()
    if (reason.trim().length < REASON_LENGTH) throw new ApiError(422, "Give a reason for the change")
    const t = tenantById(accountId)
    if (!t) throw new ApiError(404, "Account not found")
    const before = licenseRow(accountId)
    const changes: ProductAuditRecord["changes"] = []
    if (t.plan !== planId) {
      changes.push({ field: "plan", from: plans.find((p) => p.id === t.plan)?.name, to: plans.find((p) => p.id === planId)?.name })
      t.plan = planId
    }
    const base = plans.find((p) => p.id === planId) ?? plans[0]
    const next: (typeof overrides)[string] = {}
    if (o.votersPerElection && o.votersPerElection !== base.votersPerElection) next.votersPerElection = o.votersPerElection
    if (o.activeElections && o.activeElections !== base.activeElections) next.activeElections = o.activeElections
    for (const k of ["votersPerElection", "activeElections"] as const) {
      const from = before?.[k]
      const to = next[k] ?? base[k]
      if (from !== to) changes.push({ field: k, from, to })
    }
    overrides[accountId] = next
    if (changes.length === 0) throw new ApiError(422, "Nothing changed")
    productAudit.unshift({
      id: `pa-${Date.now()}`,
      at: new Date().toISOString(),
      actorId,
      resource: "licenses",
      resourceId: accountId,
      label: t.name,
      action: changes.some((c) => c.field === "plan") ? "Changed plan" : "Set override",
      changes,
      reason,
    })
  },

  audit: () => respond(productAudit),
  history: (resource: ResourceKey, id: string) => respond(productAudit.filter((r) => r.resource === resource && r.resourceId === id)),

  /** Overview series (VH-SA-001); the mock derives them deterministically. */
  overview: () => {
    const accounts = tenants.filter((t) => t.kind === "organization")
    const series = Array.from({ length: 30 }, (_, i) => {
      const d = new Date(now - (29 - i) * DAY)
      const weekend = d.getDay() === 0 || d.getDay() === 6
      const trend = 1 + i / 18
      return {
        day: d.toISOString().slice(0, 10),
        ballots: Math.round((weekend ? 420 : 980) * trend + Math.abs(Math.sin(i * 1.3)) * 400),
        signups: Math.round((weekend ? 8 : 22) * trend + Math.abs(Math.cos(i * 2.1)) * 12),
      }
    })
    return respond({
      tenants: accounts.length,
      units: tenants.filter((t) => t.kind === "unit").length,
      users: accounts.reduce((s, a) => s + Number(tenantRow(a.id)?.users ?? 0), 0),
      electionsActive: elections.filter((e) => e.status === "open" || e.status === "scheduled").length + 9,
      electionsTotal: elections.length + 63,
      perPlan: plans.map((p) => ({ plan: p.name, accounts: accounts.filter((a) => a.plan === p.id).length })),
      series,
    })
  },
}
