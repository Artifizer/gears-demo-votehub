// The session: who is signed in, the organization they act in and the panels their roles
// open. Identity comes from Keycloak (src/auth), tenants and roles from the Access API.
// `npm run dev:mock` replaces both with personas of the mock seed.

import { createContext, useContext, useMemo, useState, type ReactNode } from "react"

import { useLiveUpdates } from "@/api/live"
import { isMock } from "@/api/mode"
import { subtree } from "@/mocks/admin-api"
import { tenantById, tenantPath, userById } from "@/mocks/api"
import { users } from "@/mocks/data"
import type { Role, Tenant, User } from "@/mocks/types"

export type PanelId = "me" | "vote" | "admin" | "product"

export interface Panel {
  id: PanelId
  name: string
  description: string
  path: string
}

export const PANELS: Record<PanelId, Panel> = {
  me: { id: "me", name: "My VoteHub", description: "What you can vote in, your votes and results", path: "/me" },
  vote: { id: "vote", name: "Voting", description: "Cast a ballot", path: "/vote" },
  admin: { id: "admin", name: "Vote Admin", description: "Run your organization's elections, polls and surveys", path: "/admin" },
  product: { id: "product", name: "Product Admin", description: "Operate VoteHub across tenants", path: "/product" },
}

const ADMIN_ROLES: Role[] = ["tenant_admin", "election_manager", "observer", "auditor"]
const PRODUCT_ROLES: Role[] = ["product_admin", "product_support"]
const isProductRole = (role: Role) => PRODUCT_ROLES.includes(role)

export const ROLE_LABELS: Record<Role, string> = {
  voter: "Voter",
  election_manager: "Voting manager",
  tenant_admin: "Tenant admin",
  observer: "Observer",
  auditor: "Auditor",
  product_admin: "Product admin",
  product_support: "Product support",
}

/** Personas to switch between when identity is mocked. */
export const PERSONAS = isMock("access") ? users.map((u) => u.id) : []

interface SessionValue {
  user: User
  /** Roles in effect at the organization the user acts in. */
  roles: Role[]
  /** Organizations the user can act in (their tenant and tenants where they hold roles). */
  organizations: Tenant[]
  organization: Tenant
  setOrganization: (id: string) => void
  switchUser: (id: string) => void
  /** Panels this user may open, in display order. The Voting panel is reached from an election. */
  panels: Panel[]
  can: (panel: PanelId) => boolean
}

const SessionContext = createContext<SessionValue | null>(null)

const STORAGE_KEY = "votehub.mock.user"

/** Roles at a tenant: granted there or at a tenant above it. */
function rolesAt(user: User, tenantId: string): Role[] {
  const path = tenantPath(tenantId).map((t) => t.id)
  return [...new Set(user.roles.filter((r) => path.includes(r.tenantId)).map((r) => r.role))]
}

/** A session of a mock persona. */
export function MockSessionProvider({ children }: { children: ReactNode }) {
  const [userId, setUserId] = useState(() => localStorage.getItem(STORAGE_KEY) ?? "u-vera")
  const user = userById(userId) ?? users[0]
  const switchUser = (id: string) => {
    localStorage.setItem(STORAGE_KEY, id)
    setUserId(id)
  }
  return (
    <SessionProvider key={user.id} user={user} switchUser={switchUser}>
      {children}
    </SessionProvider>
  )
}

export function SessionProvider({ user, switchUser = () => {}, children }: { user: User; switchUser?: (id: string) => void; children: ReactNode }) {
  const [orgId, setOrgId] = useState<string>(user.tenantId)
  useLiveUpdates(user)

  const value = useMemo<SessionValue>(() => {
    // With real roles every tenant of the tree the user belongs to can be acted in.
    const orgIds = [...new Set([user.tenantId, ...user.roles.flatMap((r) => (isMock("access") || isProductRole(r.role) ? [r.tenantId] : subtree(r.tenantId)))])]
    const organizations = orgIds.flatMap((id) => tenantById(id) ?? [])
    const organization = tenantById(orgId) ?? organizations[0]
    const roles = isMock("access") ? [...new Set(user.roles.map((r) => r.role))] : rolesAt(user, organization.id)
    const can = (panel: PanelId) => {
      switch (panel) {
        case "me":
          return !roles.length || !roles.every(isProductRole)
        case "vote":
          return roles.includes("voter")
        case "admin":
          return roles.some((r) => ADMIN_ROLES.includes(r))
        case "product":
          return roles.some(isProductRole)
      }
    }
    const panels = (["me", "admin", "product"] as const).filter(can).map((p) => PANELS[p])
    return {
      user,
      roles,
      organizations,
      organization,
      setOrganization: setOrgId,
      switchUser,
      panels,
      can,
    }
  }, [user, orgId, switchUser])

  return <SessionContext.Provider value={value}>{children}</SessionContext.Provider>
}

export function useSession(): SessionValue {
  const ctx = useContext(SessionContext)
  if (!ctx) throw new Error("useSession must be used inside SessionProvider")
  return ctx
}

/** The home page for a user: the first panel their roles allow. */
export function homePath(session: Pick<SessionValue, "panels">): string {
  return session.panels[0]?.path ?? "/me"
}
