// What the Vote Admin screens call: the real APIs for users, groups, units, roles,
// elections and the licence, and the in-memory mock for gears in mock mode (see mode.ts).

import { accountOf, directory, groups as knownGroups, replace, subtree, tenantById } from "./directory"
import { ApiError } from "./errors"
import type { AdminApi, AssignmentRow, CollectionRow, GroupMember, PlanId } from "./types"

import { call, client } from "./client"
import { adminElections } from "./elections"
import { COLLECTION_TYPE, DEPARTMENT_TYPE, USER_GROUP_TYPE, USER_TYPE } from "./gts"
import { isLive } from "./mode"
import { assignments, closure, descendants, electionCollections, memberships, people, rememberGroups, tenantUsers, toTenant, userGroups } from "./platform"
import { webhooks } from "./webhooks"
import { mocks } from "./mock"

/** Elections of a tenant and those below it, from the real gear or the mock. */
const electionsOf = (orgId: string) => (mocks && !isLive("elections") ? mocks.adminApi : adminElections).elections(orgId, "")

const accountTree = (orgId: string) => subtree(accountOf(orgId)?.id ?? orgId)

async function directoryOf(tenantIds: string[]) {
  const list = await people(tenantIds)
  // Names in the mocked audit and collections come from here.
  replace(directory, [...directory.filter((d) => !tenantIds.includes(d.tenantId)), ...list])
  return list
}

const users = {
  users: (orgId) => directoryOf(subtree(orgId)),
  removeUser: async (_actorId, id) => {
    const user = directory.find((d) => d.id === id)
    if (!user) throw new ApiError(404, "User not found")
    // The user's roles and memberships go first: the platform keeps no links to clean up.
    const [held, links] = await Promise.all([assignments(), memberships()])
    for (const role of held.filter((r) => r.principal_kind === "user" && r.principal_id === id)) await roles.revokeRole(role.id)
    for (const link of links.filter((l) => l.resource_type === USER_TYPE && l.resource_id === id)) await groups.removeMember(link.group_id, id)
    await call(
      client.DELETE("/account-management/v1/tenants/{tenant_id}/users/{user_id}", {
        params: { path: { tenant_id: user.tenantId, user_id: id } },
      }),
    )
  },
} satisfies Partial<AdminApi>

const invitations = {
  invite: async (_actorId, { name, email, tenantId, role }) => {
    const [first = "", ...rest] = name.trim().split(/\s+/)
    await call(
      client.POST("/onboarding/v1/invitations", {
        body: { tenant_id: tenantId, email, first_name: first, last_name: rest.join(" "), roles: [role] },
      }),
    )
  },
  importFromGithub: async (_actorId, { tenantId, organization, team, token }) => {
    const found = await call(client.POST("/onboarding/v1/github-imports", { body: { tenant_id: tenantId, organization, team, token } }))
    return {
      id: found.id,
      truncated: found.truncated,
      members: found.members.map((m) => ({ login: m.login, firstName: m.first_name, lastName: m.last_name, email: m.email ?? undefined, status: m.status })),
    }
  },
  inviteFromGithub: async (_actorId, importId, { people, role }) => {
    const sent = await call(
      client.POST("/onboarding/v1/github-imports/{import_id}/invitations", {
        params: { path: { import_id: importId } },
        body: { people: people.map((p) => ({ login: p.login, email: p.email, first_name: p.firstName, last_name: p.lastName })), roles: [role] },
      }),
    )
    return sent.results.map((r) => ({ login: r.login, status: r.status, githubLinked: r.github_linked }))
  },
} satisfies Partial<AdminApi>

const units = {
  units: async (accountId) => {
    const root = tenantById(accountId)
    const [below, own, elections] = await Promise.all([descendants(accountId), userGroups(), electionsOf(accountId)])
    const list = [...(root ? [root] : []), ...below.map(toTenant)]
    return Promise.all(
      list.map(async (t) => ({
        ...t,
        users: (await tenantUsers(t.id)).length,
        groups: own.groups.filter((g) => g.tenantId === t.id).length,
        elections: elections.filter((e) => e.tenantId === t.id).length,
      })),
    )
  },
  createUnit: async (_actorId, parentId, name) => {
    await call(
      client.POST("/account-management/v1/tenants", {
        body: { name: name.trim(), parent_id: parentId, tenant_type: DEPARTMENT_TYPE, self_managed: false },
      }),
    )
  },
} satisfies Partial<AdminApi>

const groups = {
  groups: async (orgId) => {
    try {
      const { groups: list } = await userGroups()
      rememberGroups(list)
      const tree = accountTree(orgId)
      return list.filter((g) => tree.includes(g.tenantId))
    } catch (e) {
      // Observers and auditors see elections, not the groups behind them.
      if (e instanceof ApiError && e.status === 403) return knownGroups
      throw e
    }
  },
  groupMembers: async (groupId): Promise<GroupMember[]> => {
    const { groups: list, members } = await userGroups()
    const group = list.find((g) => g.id === groupId)
    if (!group) return []
    const nested = closure(list).get(groupId) ?? new Set<string>()
    const found = await people(accountTree(group.tenantId))
    return found
      .filter((u) => [...nested].some((id) => members.get(id)?.has(u.id)))
      .map((u) => ({ ...u, direct: members.get(groupId)?.has(u.id) ?? false }))
  },
  createGroup: async (_actorId, g) => {
    await call(
      client.POST("/resource-group/v1/groups", {
        body: { type: USER_GROUP_TYPE, name: g.name.trim(), tenant_id: g.tenantId, parent_id: g.parentId },
      }),
    )
  },
  addMember: async (groupId, userId) => {
    await call(client.POST("/resource-group/v1/memberships/{group_id}/{resource_type}/{resource_id}", member(groupId, userId)))
  },
  removeMember: async (groupId, userId) => {
    await call(client.DELETE("/resource-group/v1/memberships/{group_id}/{resource_type}/{resource_id}", member(groupId, userId)))
  },
} satisfies Partial<AdminApi>

const member = (groupId: string, userId: string) => ({
  params: { path: { group_id: groupId, resource_type: USER_TYPE, resource_id: userId } },
})

const collections = {
  collections: async (orgId): Promise<CollectionRow[]> => {
    const tree = accountTree(orgId)
    const [found, elections, assigned] = await Promise.all([
      electionCollections(),
      electionsOf(orgId),
      // Election managers choose a collection, but do not see who else manages it.
      roles.roleAssignments(orgId).catch((e: unknown) => {
        if (e instanceof ApiError && e.status === 403) return []
        throw e
      }),
    ])
    return found
      .filter((c) => tree.includes(c.tenantId))
      .map((c) => ({
        ...c,
        managers: assigned
          .filter((a) => a.collectionId === c.id)
          .map((a) => ({ id: a.principalId, name: a.principal, kind: a.kind, assignmentId: a.id })),
        electionCount: elections.filter((e) => e.collectionId === c.id).length,
      }))
  },
  createCollection: async (_actorId, c) => {
    await call(
      client.POST("/resource-group/v1/groups", { body: { type: COLLECTION_TYPE, name: c.name.trim(), tenant_id: c.tenantId } }),
    )
  },
  renameCollection: async (id, name) => {
    const params = { path: { group_id: id } }
    await call(client.PUT("/resource-group/v1/groups/{group_id}", { params, body: { name: name.trim(), parent_id: null, metadata: null } }))
  },
  removeCollection: async (id) => {
    await call(client.DELETE("/resource-group/v1/groups/{group_id}", { params: { path: { group_id: id } } }))
  },
} satisfies Partial<AdminApi>

const roles = {
  roleAssignments: async (orgId): Promise<AssignmentRow[]> => {
    const tree = accountTree(orgId)
    const [list, { groups: known }, persons, named] = await Promise.all([
      assignments(),
      userGroups(),
      directoryOf(tree),
      electionCollections(),
    ])
    return list
      .filter((a) => tree.includes(a.tenant_id))
      .map((a) => ({
        id: a.id,
        kind: a.principal_kind,
        principalId: a.principal_id,
        principal: (a.principal_kind === "group" ? known : persons).find((p) => p.id === a.principal_id)?.name ?? a.principal_id,
        role: a.role,
        tenantId: a.tenant_id,
        collectionId: a.collection_id ?? undefined,
        collections: a.collection_id ? [named.find((c) => c.id === a.collection_id)?.name ?? a.collection_id] : undefined,
      }))
  },
  assignRole: async (_actorId, a) => {
    await call(
      client.POST("/access/v1/role-assignments", {
        body: { tenant_id: a.tenantId, role: a.role, principal_kind: a.kind, principal_id: a.principalId, collection_id: a.collectionId },
      }),
    )
  },
  revokeRole: async (id) => {
    await call(client.DELETE("/access/v1/role-assignments/{id}", { params: { path: { id } } }))
  },
} satisfies Partial<AdminApi>

const licensing = {
  license: async (orgId) => {
    const [mocked, elections, license, catalog] = await Promise.all([
      mocks?.adminApi.license(orgId),
      electionsOf(accountOf(orgId)?.id ?? orgId),
      call(client.GET("/licensing/v1/license")),
      call(client.GET("/licensing/v1/catalog")),
    ])
    const plans = catalog.plans.map((p) => ({
      id: p.id as PlanId,
      name: p.name,
      tagline: p.positioning,
      price: p.list_price_cents / 100,
      votersPerElection: p.limits.voters_per_election,
      activeElections: p.limits.active_elections,
      secretBallots: p.limits.secret_ballots,
    }))
    const base = plans.find((p) => p.id === license.plan) ?? plans[0]
    const account = tenantById(license.account_id)
    const active = elections.filter((e) => e.status === "scheduled" || e.status === "open")
    // The mocked elections check the plan here.
    if (account) account.plan = license.plan
    return {
      account,
      plan: {
        ...base,
        votersPerElection: license.limits.voters_per_election,
        activeElections: license.limits.active_elections,
        secretBallots: license.limits.secret_ballots,
      },
      plans,
      usage: mocked && !isLive("elections")
        ? mocked.usage
        : {
            activeElections: license.usage.active_elections,
            largestElection: Math.max(0, ...active.map((e) => e.eligibleCount)),
            secretElections: active.filter((e) => e.secrecy === "secret").length,
            ballotsThisMonth: isLive("results") ? elections.reduce((sum, e) => sum + e.votedCount, 0) : (mocked?.usage.ballotsThisMonth ?? 0),
          },
    }
  },
  changePlan: async (_actorId, _accountId, plan) => {
    await call(client.PUT("/licensing/v1/license", { body: { plan } }))
  },
} satisfies Partial<AdminApi>

const live: AdminApi = { ...users, ...units, ...invitations, ...groups, ...roles, ...collections, ...licensing, ...adminElections, ...webhooks }

export const adminApi: AdminApi = mocks
  ? {
      ...mocks.adminApi,
      ...(isLive("account-management") && { ...users, ...units }),
      ...(isLive("onboarding") && invitations),
      ...(isLive("resource-group") && groups),
      ...(isLive("access") && roles),
      ...(isLive("elections") && isLive("access") && isLive("resource-group") && collections),
      ...(isLive("licensing") && licensing),
      ...(isLive("elections") && adminElections),
      ...(isLive("notifications") && webhooks),
    }
  : live
