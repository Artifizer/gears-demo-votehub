// Mock session: who is signed in and which organization they act in. Plan phase 6.2
// replaces the persona picker with Keycloak sign-in (oidc-client-ts); roles then come
// from the token and the platform's RBAC, and the panels stay as they are.

import { createContext, useContext, useMemo, useState, type ReactNode } from "react"

import { tenantById, userById } from "@/mocks/api"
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
  me: { id: "me", name: "My VoteHub", description: "Your elections, votes and results", path: "/me" },
  vote: { id: "vote", name: "Voting", description: "Cast a ballot", path: "/vote" },
  admin: { id: "admin", name: "Vote Admin", description: "Run your organization's elections", path: "/admin" },
  product: { id: "product", name: "Product Admin", description: "Operate VoteHub across tenants", path: "/product" },
}

const ADMIN_ROLES: Role[] = ["tenant_admin", "election_manager", "observer", "auditor"]
const PRODUCT_ROLES: Role[] = ["product_admin", "product_support"]

export const ROLE_LABELS: Record<Role, string> = {
  voter: "Voter",
  election_manager: "Election manager",
  tenant_admin: "Tenant admin",
  observer: "Observer",
  auditor: "Auditor",
  product_admin: "Product admin",
  product_support: "Product support",
}

/** Demo personas offered by the sign-in stand-in. */
export const PERSONAS = users.map((u) => u.id)

interface SessionValue {
  user: User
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

export function SessionProvider({ children }: { children: ReactNode }) {
  const [userId, setUserId] = useState(() => localStorage.getItem(STORAGE_KEY) ?? "u-maya")
  const user = userById(userId) ?? users[0]
  const [orgId, setOrgId] = useState<string>(user.tenantId)

  const value = useMemo<SessionValue>(() => {
    const roles = [...new Set(user.roles.map((r) => r.role))]
    const orgIds = [...new Set([user.tenantId, ...user.roles.map((r) => r.tenantId)])]
    const organizations = orgIds.flatMap((id) => tenantById(id) ?? [])
    const organization = tenantById(orgId) ?? organizations[0]
    const can = (panel: PanelId) => {
      switch (panel) {
        case "me":
          return !roles.every((r) => PRODUCT_ROLES.includes(r))
        case "vote":
          return roles.includes("voter")
        case "admin":
          return roles.some((r) => ADMIN_ROLES.includes(r))
        case "product":
          return roles.some((r) => PRODUCT_ROLES.includes(r))
      }
    }
    const panels = (["me", "admin", "product"] as const).filter(can).map((p) => PANELS[p])
    return {
      user,
      roles,
      organizations,
      organization,
      setOrganization: setOrgId,
      switchUser: (id: string) => {
        const next = userById(id)
        if (!next) return
        localStorage.setItem(STORAGE_KEY, id)
        setUserId(id)
        setOrgId(next.tenantId)
      },
      panels,
      can,
    }
  }, [user, orgId])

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
