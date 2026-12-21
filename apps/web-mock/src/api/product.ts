// What the Product Admin screens call. Tenants and users are read from Account
// Management; the other resources, and every edit, wait for the Product Admin gear.

import { productApi as mock, type ResourceKey, type Row } from "@/mocks/product-api"
import { tenants } from "@/mocks/data"

import { isLive } from "./mode"
import { descendants, personName, tenantUsers, toTenant } from "./platform"

export const LIVE_RESOURCES: ResourceKey[] = isLive("account-management") ? ["tenants", "users"] : []

const rootId = () => tenants.find((t) => t.kind === "root")?.id ?? ""

async function tenantRows(): Promise<Row[]> {
  const list = await descendants(rootId())
  return list.map((t) => ({
    id: t.id,
    name: t.name,
    kind: toTenant(t).kind,
    parent: list.find((p) => p.id === t.parent_id)?.name ?? "—",
    status: t.status,
    createdAt: t.created_at,
  }))
}

async function userRows(): Promise<Row[]> {
  const root = tenants.filter((t) => t.kind === "root")
  const list = [...root, ...(await descendants(rootId())).map(toTenant)]
  const pages = await Promise.all(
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
  return pages.flat()
}

function rows(resource: ResourceKey): Promise<Row[]> {
  if (!LIVE_RESOURCES.includes(resource)) return mock.list(resource)
  return resource === "tenants" ? tenantRows() : userRows()
}

export const productApi: typeof mock = {
  ...mock,
  list: rows,
  get: async (resource, id) => {
    if (!LIVE_RESOURCES.includes(resource)) return mock.get(resource, id)
    return (await rows(resource)).find((r) => r.id === id) ?? null
  },
}
