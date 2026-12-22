// Reads of the real platform APIs in the shapes the screens use: Account Management
// (tenants, users), Resource Group (groups, memberships) and Access (roles).

import * as known from "./directory"
import { replace } from "./directory"
import { ApiError } from "./errors"
import type { DirectoryUser, Group, Role, RoleAssignment, Tenant, TenantKind, User } from "./types"

import type { Account } from "@/auth/auth"

import { all, call, client, type Schemas } from "./client"
import { COLLECTION_TYPE, DEPARTMENT_TYPE, ORGANIZATION_TYPE, USER_GROUP_TYPE, USER_TYPE } from "./gts"
import { isLive } from "./mode"
import { mocks } from "./mock"

const PRODUCT_ROLES: Role[] = ["product_admin", "product_support"]
/** Roles that may list users and groups (docs/arch/authorization.md §2.2). */
const DIRECTORY_ROLES: Role[] = ["tenant_admin", "election_manager"]

function tenantKind(type: string | null | undefined): TenantKind {
  if (type === ORGANIZATION_TYPE) return "organization"
  return type === DEPARTMENT_TYPE ? "unit" : "root"
}

export function toTenant(t: Schemas["TenantDto"]): Tenant {
  return { id: t.id, name: t.name, kind: tenantKind(t.tenant_type), parentId: t.parent_id ?? undefined }
}

export function personName(u: Schemas["UserDto"]): string {
  return u.display_name ?? ([u.first_name, u.last_name].filter(Boolean).join(" ") || u.username)
}

/** Every tenant below `tenantId`. */
export function descendants(tenantId: string): Promise<Schemas["TenantDto"][]> {
  return all((cursor) =>
    client.GET("/account-management/v1/tenants/{tenant_id}/children", {
      params: { path: { tenant_id: tenantId }, query: { recursive: true, limit: 200, cursor } },
    }),
  )
}

export function tenantUsers(tenantId: string): Promise<Schemas["UserDto"][]> {
  return all((cursor) =>
    client.GET("/account-management/v1/tenants/{tenant_id}/users", {
      params: { path: { tenant_id: tenantId }, query: { limit: 200, cursor } },
    }),
  )
}

export function memberships(): Promise<Schemas["MembershipDto"][]> {
  // By default the list is ordered by group alone, and a page that ends inside a group
  // loses the rest of it (docs/PLATFORM-GAPS.md). The cursor carries the order to the later pages.
  const query = (cursor?: string) => (cursor ? { limit: 200, cursor } : { limit: 200, $orderby: "resource_id asc" })
  return all((cursor) => client.GET("/resource-group/v1/memberships", { params: { query: query(cursor) } }))
}

/** The groups and, for each, itself and all groups nested in it. */
export function closure(groups: { id: string; parentId?: string }[]): Map<string, Set<string>> {
  const parent = new Map(groups.map((g) => [g.id, g.parentId]))
  const within = new Map(groups.map((g) => [g.id, new Set<string>()]))
  for (const g of groups) {
    for (let id: string | undefined = g.id; id; id = parent.get(id)) within.get(id)?.add(g.id)
  }
  return within
}

/** Election collections the caller may see; none for those who may not list groups. */
export async function electionCollections(): Promise<{ id: string; name: string; tenantId: string }[]> {
  try {
    const found = await all((cursor) => client.GET("/resource-group/v1/groups", { params: { query: { limit: 200, cursor } } }))
    return found
      .filter((g) => g.type === COLLECTION_TYPE)
      .map((g) => ({ id: g.id, name: g.name, tenantId: g.hierarchy.tenant_id }))
      .sort((a, b) => a.name.localeCompare(b.name))
  } catch (e) {
    if (e instanceof ApiError && e.status === 403) return []
    throw e
  }
}

/** User groups the caller may see, counting each member once, nested groups included. */
export async function userGroups(): Promise<{ groups: Group[]; members: Map<string, Set<string>> }> {
  const [found, links] = await Promise.all([
    all((cursor) => client.GET("/resource-group/v1/groups", { params: { query: { limit: 200, cursor } } })),
    memberships(),
  ])
  const list = found
    .filter((g) => g.type === USER_GROUP_TYPE)
    .map((g) => ({ id: g.id, name: g.name, tenantId: g.hierarchy.tenant_id, parentId: g.hierarchy.parent_id ?? undefined }))
    .sort((a, b) => a.name.localeCompare(b.name))
  const direct = new Map<string, Set<string>>(list.map((g) => [g.id, new Set()]))
  for (const link of links) if (link.resource_type === USER_TYPE) direct.get(link.group_id)?.add(link.resource_id)
  const nested = closure(list)
  const groups = list.map((g) => {
    const people = new Set([...(nested.get(g.id) ?? [])].flatMap((id) => [...(direct.get(id) ?? [])]))
    return { ...g, memberCount: people.size }
  })
  return { groups, members: direct }
}

export async function assignments(tenantId?: string): Promise<Schemas["RoleAssignment"][]> {
  const list = await call(client.GET("/access/v1/role-assignments", { params: { query: { tenant_id: tenantId } } }))
  return list.items
}

/** People of the tenants with their groups and roles, as the Users page lists them. */
export async function people(tenantIds: string[]): Promise<DirectoryUser[]> {
  const [pages, found, roles] = await Promise.all([
    Promise.all(tenantIds.map(async (id) => ({ id, users: await tenantUsers(id) }))),
    userGroups(),
    // Election managers list people but not their roles.
    assignments().catch((e: unknown) => {
      if (e instanceof ApiError && e.status === 403) return []
      throw e
    }),
  ])
  const nested = closure(found.groups)
  return pages.flatMap(({ id: tenantId, users }) =>
    users.map((u) => {
      const own = found.groups.filter((g) => [...(nested.get(g.id) ?? [])].some((id) => found.members.get(id)?.has(u.id)))
      const groupIds = own.map((g) => g.id)
      const held = roles.filter((r) => (r.principal_kind === "user" ? r.principal_id === u.id : groupIds.includes(r.principal_id)))
      return {
        id: u.id,
        name: personName(u),
        email: u.email ?? "",
        tenantId,
        status: "active" as const,
        roles: [...new Set(held.map((r) => r.role))],
        groupIds,
      }
    }),
  )
}

/** The signed-in user with real tenants, roles and groups; also puts them into ./directory. */
export async function loadUser(account: Account): Promise<User> {
  const me = await call(client.GET("/access/v1/me"))
  const at = new Map(me.tenants.map((t) => [t.tenant_id, t]))
  let tenants: Tenant[] = me.tenants.map((t) => ({
    id: t.tenant_id,
    name: t.name,
    kind: tenantKind(t.tenant_type),
    parentId: t.parent_id ?? undefined,
  }))
  const collections = me.tenants.some((t) => t.collections?.length) ? await electionCollections() : []
  // A role shows where it was granted, not again in every unit that inherits it.
  const roles: RoleAssignment[] = me.tenants.flatMap((t) =>
    t.roles
      .filter((role) => !(t.parent_id && at.get(t.parent_id)?.roles.includes(role)))
      .map((role) => {
        if (role !== "election_manager" || !t.collections?.length) return { role, tenantId: t.tenant_id }
        const names = t.collections.map((id) => collections.find((c) => c.id === id)?.name ?? id)
        return { role, tenantId: t.tenant_id, collections: names, collectionIds: t.collections }
      }),
  )
  const user: User = {
    id: me.user_id,
    name: account.name,
    email: account.email,
    tenantId: me.tenant_id,
    title: "",
    groupIds: me.groups.map((g) => g.id),
    roles,
    signInMethods: [],
    lastSignIn: account.signedInAt ?? "",
  }
  let groups: Group[] = me.groups.map((g) => ({ id: g.id, name: g.name, tenantId: g.tenant_id, parentId: g.parent_id ?? undefined, memberCount: 0 }))
  const holds = (wanted: Role[]) => roles.some((r) => wanted.includes(r.role))
  const productTenant = roles.find((r) => PRODUCT_ROLES.includes(r.role))?.tenantId
  if (productTenant && isLive("account-management")) {
    tenants = [...tenants, ...(await descendants(productTenant)).map(toTenant)]
  }
  if (holds(DIRECTORY_ROLES)) {
    if (isLive("resource-group")) groups = merge((await userGroups()).groups, groups)
    if (isLive("licensing")) {
      const { account_id, plan } = await call(client.GET("/licensing/v1/license"))
      // An administrator of a unit does not see the organization: its plan counts all the same.
      const account = tenants.some((t) => t.id === account_id)
      tenants = tenants.map((t) => (account ? t.id === account_id : !t.parentId) ? { ...t, plan } : t)
    }
  }
  mocks?.adopt(account.username, user.id)
  replace(known.tenants, tenants)
  replace(known.groups, groups)
  // In mock mode the personas stay: past activity in the mocked audit names them.
  replace(known.users, [user, ...known.users.filter((u) => u.id !== user.id)])
  return user
}

const merge = (first: Group[], second: Group[]) => [...first, ...second.filter((g) => !first.some((x) => x.id === g.id))]

/** Refreshes the groups the screens look up. */
export function rememberGroups(groups: Group[]): void {
  replace(known.groups, merge(groups, known.groups.filter((g) => g.memberCount === 0 && !groups.some((x) => x.id === g.id))))
}
