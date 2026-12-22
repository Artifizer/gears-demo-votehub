import { useMutation, useQueryClient } from "@tanstack/react-query"
import type { ReactNode } from "react"
import { toast } from "sonner"

import { Card, CardContent } from "@/components/ui/card"
import { Skeleton } from "@/components/ui/skeleton"
import { initials } from "@/lib/format"
import { useSession } from "@/lib/session"
import { cn } from "@/lib/utils"
import { tenantPath } from "@/mocks/api"
import { users } from "@/mocks/data"
import { directory } from "@/mocks/admin-data"
import type { Role } from "@/mocks/types"

const STAFF: Role[] = ["tenant_admin", "election_manager", "observer", "auditor"]

/** The organization the admin acts in, the user, and what they may change. */
export function useAdminContext() {
  const { organization, user, roles } = useSession()
  const here = tenantPath(organization.id).map((t) => t.id)
  const sees = user.roles.filter((r) => STAFF.includes(r.role) && here.includes(r.tenantId))
  return {
    org: organization,
    user,
    roles,
    isAdmin: roles.includes("tenant_admin"),
    /** Whether every role here is limited to some election collections. */
    isLimited: sees.length > 0 && sees.every((r) => r.collections),
    canManageElections: roles.includes("tenant_admin") || roles.includes("election_manager"),
  }
}

/** A mutation that toasts its outcome and refreshes the admin queries. */
export function useAdminMutation<TArgs, TResult>(fn: (args: TArgs) => Promise<TResult>, success?: string | ((r: TResult) => string)) {
  const qc = useQueryClient()
  return useMutation({
    mutationFn: fn,
    onSuccess: (r) => {
      void qc.invalidateQueries({ queryKey: ["admin"] })
      void qc.invalidateQueries({ queryKey: ["me"] })
      // Faculties, groups and the plan are also part of the session.
      void qc.invalidateQueries({ queryKey: ["session"] })
      if (success) toast.success(typeof success === "function" ? success(r) : success)
    },
    onError: (e: Error) => toast.error(e.message),
  })
}

export function StatCard({
  label,
  value,
  hint,
  icon,
  children,
}: {
  label: ReactNode
  value?: ReactNode
  hint?: ReactNode
  icon?: ReactNode
  children?: ReactNode
}) {
  return (
    <Card className="gap-0 py-4">
      <CardContent className="space-y-1 px-5">
        <div className="flex items-center justify-between text-xs text-muted-foreground">
          <span>{label}</span>
          <span className="[&>svg]:size-4">{icon}</span>
        </div>
        {value === undefined ? (
          <Skeleton className="h-8 w-20" />
        ) : (
          <p className="tabular text-2xl font-semibold tracking-tight">{value}</p>
        )}
        {hint && <p className="text-xs text-muted-foreground">{hint}</p>}
        {children}
      </CardContent>
    </Card>
  )
}

/** A usage bar against a limit; turns amber near the limit and red at it. */
export function Meter({ value, max, className }: { value: number; max: number; className?: string }) {
  const ratio = max ? Math.min(1, value / max) : 0
  return (
    <div
      role="meter"
      aria-valuenow={value}
      aria-valuemax={max}
      aria-valuemin={0}
      className={cn("h-1.5 overflow-hidden rounded-full bg-muted", className)}
    >
      <div
        className={cn(
          "h-full rounded-full transition-all",
          ratio >= 1 ? "bg-destructive" : ratio >= 0.8 ? "bg-warning" : "bg-primary",
        )}
        style={{ width: `${ratio * 100}%` }}
      />
    </div>
  )
}

export function personName(id: string): string {
  if (id === "system") return "VoteHub"
  return users.find((u) => u.id === id)?.name ?? directory.find((u) => u.id === id)?.name ?? id
}

export function PersonChip({ name, sub }: { name: string; sub?: string }) {
  return (
    <span className="flex items-center gap-2.5">
      <span className="flex size-7 shrink-0 items-center justify-center rounded-full bg-primary/10 text-[11px] font-semibold text-primary">
        {initials(name)}
      </span>
      <span className="grid leading-tight">
        <span className="text-sm font-medium">{name}</span>
        {sub && <span className="text-xs text-muted-foreground">{sub}</span>}
      </span>
    </span>
  )
}
