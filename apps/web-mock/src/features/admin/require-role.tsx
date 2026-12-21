import type { ReactNode } from "react"
import { Navigate } from "react-router"

import { useSession } from "@/lib/session"
import type { Role } from "@/mocks/types"

/** Client-side guard for role-gated screens; the server enforces the same rules. */
export function RequireRole({ roles, children }: { roles: Role[]; children: ReactNode }) {
  const session = useSession()
  return session.roles.some((r) => roles.includes(r)) ? children : <Navigate to="/admin" replace />
}
