// What the Product Admin screens call: tenants and users of Account Management,
// collections of Resource Group, and the resources the gears register with Product Admin.
// Every change goes through Product Admin, which records it with its reason.

import { directory, plans, type Plan } from "@/mocks/admin-data"
import { ApiError, tenantById } from "@/mocks/api"
import { accountOf, subtree } from "@/mocks/admin-api"
import { tenants } from "@/mocks/data"
import { RESOURCE_TYPE } from "@/mocks/gts"
import { productApi as mock, type ProductAuditRecord, type ResourceKey, type Row } from "@/mocks/product-api"
import type { PlanId } from "@/mocks/types"

import { call, client, pages, type Schemas } from "./client"
import { WEBHOOK_EVENT } from "./gts"
import { isLive } from "./mode"
import { descendants, electionCollections, personName, tenantUsers, toTenant } from "./platform"

const PANEL_LIVE = isLive("product-admin") && isLive("account-management")

export const LIVE_RESOURCES: ResourceKey[] = [
  ...(isLive("account-management") ? (["tenants", "users"] as const) : []),
  ...(PANEL_LIVE ? (["elections", "collections", "licenses", "webhooks"] as const) : []),
]

/** The resources Product Admin serves, by the names of the screens. */
const TYPE: Partial<Record<ResourceKey, string>> = {
  elections: RESOURCE_TYPE.election,
  licenses: RESOURCE_TYPE.license,
  webhooks: RESOURCE_TYPE.webhook,
}

type Item = Schemas["AdminItem"] & { data: Record<string, unknown> }

const rootId = () => tenants.find((t) => t.kind === "root")?.id ?? ""

const items = (type: string, filter?: string) =>
  pages((cursor) =>
    client.GET("/product-admin/v1/resources/{type_id}", {
      params: { path: { type_id: type }, query: { limit: 100, cursor, $filter: cursor ? undefined : filter } },
    }),
  ) as Promise<Item[]>

/** One resource; undefined when there is none, for example no result of a draft. */
async function item(type: string, id: string): Promise<Item | undefined> {
  try {
    const params = { path: { type_id: type, id } }
    return (await call(client.GET("/product-admin/v1/resources/{type_id}/{id}", { params }))) as Item
  } catch (e) {
    if (e instanceof ApiError && e.status === 404) return undefined
    throw e
  }
}

const owner = (i: Item) => ({ tenant: tenantById(i.owner_tenant_id)?.name ?? i.owner_tenant_id, tenantId: i.owner_tenant_id, version: i.version })

function electionRow(i: Item, result: Item | undefined, collections: Map<string, string>): Row {
  const e = i.data
  return {
    id: i.id,
    ...owner(i),
    title: e.title,
    description: e.description,
    account: accountOf(i.owner_tenant_id)?.name,
    collection: collections.get(String(e.collection_group_id)),
    kind: e.kind,
    status: e.status,
    secrecy: e.secrecy,
    opensAt: e.opens_at,
    closesAt: e.closes_at,
    eligible: e.eligible_count,
    voted: result?.data.participated ?? 0,
    voterLimit: e.voter_limit,
  }
}

const planNamed = (id: unknown) => plans.find((p) => p.id === id)

function licenseRow(i: Item): Row {
  const l = i.data
  const plan = planNamed(l.plan_id)
  const LABEL: Record<string, string> = { voters_per_election: "Voters per activity", active_elections: "Active activities", secret_ballots: "Secret ballots" }
  return {
    id: i.id,
    ...owner(i),
    account: tenantById(i.id)?.name ?? i.id,
    plan: l.plan_id,
    planName: plan?.name ?? l.plan_id,
    price: plan?.price,
    votersPerElection: l.voters_per_election,
    activeElections: l.active_elections,
    secretBallots: l.secret_ballots,
    overridden: Object.entries((l.overrides ?? {}) as Record<string, unknown>)
      .filter(([, value]) => value !== null)
      .map(([key]) => LABEL[key] ?? key),
    activeUsed: l.active_elections_used,
    changedAt: l.changed_at,
  }
}

const eventName = (type: string) => Object.entries(WEBHOOK_EVENT).find(([, id]) => id === type)?.[0] ?? type

function webhookRow(i: Item): Row {
  const w = i.data
  return {
    id: i.id,
    ...owner(i),
    name: w.name,
    url: w.url,
    events: ((w.event_types ?? []) as string[]).map(eventName),
    enabled: w.enabled,
    lastDelivery: w.last_delivery_status,
    createdAt: w.created_at,
  }
}

const collectionNames = async () => new Map((await electionCollections()).map((c) => [c.id, c.name]))

async function electionRows(): Promise<Row[]> {
  const [list, results, names] = await Promise.all([items(RESOURCE_TYPE.election), items(RESOURCE_TYPE.result), collectionNames()])
  const counted = new Map(results.map((r) => [r.id, r]))
  return list.map((e) => electionRow(e, counted.get(e.id), names))
}

async function collectionRows(): Promise<Row[]> {
  const [list, elections] = await Promise.all([electionCollections(), items(RESOURCE_TYPE.election)])
  return list.map((c) => ({
    id: c.id,
    name: c.name,
    tenant: tenantById(c.tenantId)?.name,
    tenantId: c.tenantId,
    elections: elections.filter((e) => e.data.collection_group_id === c.id).length,
  }))
}

async function tenantRows(): Promise<Row[]> {
  const [list, licenses, elections] = await Promise.all([
    descendants(rootId()),
    PANEL_LIVE ? items(RESOURCE_TYPE.license) : [],
    PANEL_LIVE ? items(RESOURCE_TYPE.election) : [],
  ])
  const planOf = new Map(licenses.map((l) => [l.id, planNamed(l.data.plan_id)?.name]))
  return list.map((t) => ({
    id: t.id,
    name: t.name,
    kind: toTenant(t).kind,
    parent: list.find((p) => p.id === t.parent_id)?.name ?? "—",
    plan: planOf.get(t.id) ?? "inherits",
    status: t.status,
    elections: elections.filter((e) => subtree(t.id).includes(e.owner_tenant_id)).length,
    createdAt: t.created_at,
  }))
}

async function userRows(): Promise<Row[]> {
  const root = tenants.filter((t) => t.kind === "root")
  const list = [...root, ...(await descendants(rootId())).map(toTenant)]
  const found = await Promise.all(
    list.map(async (tenant) =>
      (await tenantUsers(tenant.id)).map((u) => ({
        id: u.id,
        name: personName(u),
        username: u.username,
        email: u.email ?? "",
        tenant: tenant.name,
        tenantId: tenant.id,
      })),
    ),
  )
  return found.flat()
}

async function rows(resource: ResourceKey): Promise<Row[]> {
  if (!LIVE_RESOURCES.includes(resource)) return mock.list(resource)
  switch (resource) {
    case "tenants":
      return tenantRows()
    case "users":
      return userRows()
    case "elections":
      return electionRows()
    case "collections":
      return collectionRows()
    case "licenses":
      return (await items(RESOURCE_TYPE.license)).map(licenseRow)
    case "webhooks":
      return (await items(RESOURCE_TYPE.webhook)).map(webhookRow)
  }
}

async function one(resource: ResourceKey, id: string): Promise<Row | null> {
  if (!LIVE_RESOURCES.includes(resource)) return mock.get(resource, id)
  const type = TYPE[resource]
  if (!type) return (await rows(resource)).find((r) => r.id === id) ?? null
  const found = await item(type, id)
  if (!found) return null
  if (resource === "licenses") return licenseRow(found)
  if (resource === "webhooks") return webhookRow(found)
  return electionRow(found, await item(RESOURCE_TYPE.result, id), await collectionNames())
}

/** One change of one resource, against the version its reader saw. */
async function change(resource: ResourceKey, row: Row, patch: Record<string, unknown>, reason: string): Promise<void> {
  const params = { path: { type_id: TYPE[resource] ?? "", id: row.id } }
  const body = { patch, reason: reason.trim(), version: Number(row.version), idempotency_key: crypto.randomUUID() }
  await call(client.PATCH("/product-admin/v1/resources/{type_id}/{id}", { params, body }))
}

async function auditRecords(filter?: string): Promise<ProductAuditRecord[]> {
  const list = await pages((cursor) =>
    client.GET("/product-admin/v1/audit", { params: { query: { limit: 100, cursor, $filter: cursor ? undefined : filter } } }),
  )
  if (list.some((r) => !directory.some((d) => d.id === r.actor_id))) {
    // The names of the actors: product administrators are users of the root tenant.
    const known = await tenantUsers(rootId())
    for (const u of known.filter((k) => !directory.some((d) => d.id === k.id)))
      directory.push({ id: u.id, name: personName(u), email: u.email ?? "", tenantId: rootId(), status: "active", roles: [], groupIds: [] })
  }
  return list.map((r) => ({
    id: r.id,
    at: r.at,
    actorId: r.actor_id,
    resource: (Object.keys(TYPE) as ResourceKey[]).find((key) => TYPE[key] === r.target_type) ?? "elections",
    resourceId: r.target_id,
    label: r.target_label ?? tenantById(r.target_id)?.name ?? r.target_id,
    action: r.outcome === "rejected" ? "Refused change" : r.outcome === "pending" ? "Change without an answer" : "Changed",
    changes: r.changes.map((c) => ({ field: c.field, from: shown(c.before), to: shown(c.after) })),
    reason: r.reason,
    error: r.error ?? undefined,
  }))
}

const shown = (value: unknown) => (value !== null && typeof value === "object" ? JSON.stringify(value) : value)

async function overview(): ReturnType<typeof mock.overview> {
  const o = await call(client.GET("/product-admin/v1/overview"))
  const signups = new Map(o.signups_per_day.map((d) => [d.day, d.count]))
  return {
    tenants: o.organizations,
    units: o.departments,
    users: o.users,
    electionsActive: o.active_elections,
    electionsTotal: o.total_elections,
    perPlan: plans.map((p) => ({ plan: p.name, accounts: o.accounts_per_plan[p.id] ?? 0 })),
    series: o.ballots_per_day.map((d) => ({ day: d.day, ballots: d.count, signups: signups.get(d.day) ?? 0 })),
  }
}

/** Only what differs from the plan is an override; null takes one away. */
function overridesOf(plan: Plan | undefined, wanted: { votersPerElection?: number; activeElections?: number }) {
  const over = (value: number | undefined, of: number | undefined) => (value === undefined || value === of ? null : value)
  return {
    voters_per_election: over(wanted.votersPerElection, plan?.votersPerElection),
    active_elections: over(wanted.activeElections, plan?.activeElections),
  }
}

export const productApi: typeof mock = {
  ...mock,
  list: rows,
  get: one,
  ...(PANEL_LIVE && {
    update: async (_actorId, resource, row, patch, reason) => change(resource, row, patch, reason),
    changePlan: async (_actorId, row, planId: PlanId, wanted, reason) =>
      change("licenses", row, { plan_id: planId, overrides: overridesOf(planNamed(planId), wanted) }, reason),
    audit: () => auditRecords(),
    history: (_resource, id) => auditRecords(`target_id eq ${id}`),
    overview,
  }),
}
