// The organizations, groups and people the signed-in user can see, kept in memory: screens
// look names and hierarchies up here. ./platform fills it from the server, the mocks from
// their demo data.

import type { DirectoryUser, Group, Tenant, User } from "./types"

export const tenants: Tenant[] = []
export const groups: Group[] = []
/** The signed-in user; in mock mode also the personas. */
export const users: User[] = []
/** People as Account Management lists them. */
export const directory: DirectoryUser[] = []

/** Replaces the content of one of the lists. */
export const replace = <T>(list: T[], items: T[]) => void list.splice(0, list.length, ...items)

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

export function memberCount(groupIds: string[]) {
  // Nested groups are contained in their parents; count each person once.
  const roots = groupIds.filter((id) => {
    const g = groups.find((x) => x.id === id)
    return !(g?.parentId && groupIds.includes(g.parentId))
  })
  return roots.reduce((s, id) => s + (groups.find((g) => g.id === id)?.memberCount ?? 0), 0)
}
