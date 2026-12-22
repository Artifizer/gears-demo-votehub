import type { ReactNode } from "react"

import { MockBadge } from "./mock-badge"

export function PageHeader({
  title,
  description,
  actions,
  mock,
}: {
  title: ReactNode
  description?: ReactNode
  actions?: ReactNode
  mock?: boolean
}) {
  return (
    <div data-slot="page-header" className="flex flex-col gap-3 sm:flex-row sm:items-end sm:justify-between">
      <div className="space-y-1">
        <div className="flex items-center gap-2">
          <h1 data-slot="page-title" className="font-heading text-2xl font-semibold tracking-tight">{title}</h1>
          {mock && <MockBadge />}
        </div>
        {description && <p data-slot="page-description" className="text-sm text-muted-foreground">{description}</p>}
      </div>
      {actions && <div data-slot="page-actions" className="flex items-center gap-2">{actions}</div>}
    </div>
  )
}

export function SectionTitle({ children, action }: { children: ReactNode; action?: ReactNode }) {
  return (
    <div data-slot="section-title" className="flex items-center justify-between">
      <h2 className="text-sm font-semibold tracking-tight">{children}</h2>
      {action}
    </div>
  )
}

export function EmptyState({ icon, title, children }: { icon: ReactNode; title: string; children?: ReactNode }) {
  return (
    <div data-slot="empty-state" className="flex flex-col items-center justify-center gap-2 rounded-xl border border-dashed px-6 py-12 text-center">
      <div className="flex size-10 items-center justify-center rounded-full bg-muted text-muted-foreground">{icon}</div>
      <p className="font-medium">{title}</p>
      {children && <p className="max-w-sm text-sm text-muted-foreground">{children}</p>}
    </div>
  )
}
