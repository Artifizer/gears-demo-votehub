import { ArrowLeft, Building2, CreditCard, History, Lock, Vote } from "lucide-react"
import type { ReactNode } from "react"
import { Link, Navigate, useParams } from "react-router"

import { EmptyState } from "@/components/common/page-header"
import { MockBadge } from "@/components/common/mock-badge"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card"
import { Skeleton } from "@/components/ui/skeleton"
import { Tooltip, TooltipContent, TooltipTrigger } from "@/components/ui/tooltip"
import { Meter, personName } from "@/features/admin/common"
import { StatusBadge } from "@/features/elections/election-meta"
import { number, percent, relativeTime } from "@/lib/format"
import { subtree } from "@/mocks/admin-api"
import { tenants } from "@/mocks/data"
import type { Row } from "@/mocks/product-api"
import type { ElectionStatus } from "@/mocks/types"

import { ChangePlanDialog, EditMetadataDialog } from "./edit-dialogs"
import { FieldValue } from "./field-value"
import { useCanWrite, useResource, useResourceHistory, useResourceList } from "./queries"
import { resourceDef, type ResourceDef } from "./registry"

/** A generated detail page: every registered field, read-only unless the gear marks it editable. */
export function ResourceDetailPage() {
  const { resource, id = "" } = useParams()
  const def = resourceDef(resource)
  const { data: row, isPending } = useResource(def?.key ?? "tenants", id)
  const canWrite = useCanWrite()

  if (!def) return <Navigate to="/product" replace />
  const Icon = def.icon

  if (isPending) return <Skeleton className="h-96 w-full rounded-xl" />
  if (!row)
    return (
      <EmptyState icon={<Icon />} title={`${def.label} not found`}>
        <Link to={`/product/${def.key}`} className="text-primary underline">
          Back to {def.plural.toLowerCase()}
        </Link>
      </EmptyState>
    )

  const hasEditable = def.fields.some((f) => f.editable)
  // Tenants, users and collections are changed in their own gears, not here.
  const hasHistory = def.mock || hasEditable || def.key === "licenses"

  return (
    <div className="space-y-6">
      <Link to={`/product/${def.key}`} className="inline-flex items-center gap-1 text-sm text-muted-foreground hover:text-foreground">
        <ArrowLeft className="size-3.5" />
        {def.plural}
      </Link>

      <div className="flex flex-col gap-4 sm:flex-row sm:items-start sm:justify-between">
        <div className="flex min-w-0 items-start gap-3">
          <span className="flex size-11 shrink-0 items-center justify-center rounded-lg bg-primary/10 text-primary">
            <Icon className="size-5" />
          </span>
          <div className="min-w-0 space-y-1">
            <div className="flex flex-wrap items-center gap-2">
              <h1 className="font-heading text-2xl font-semibold tracking-tight">{String(row[def.titleKey])}</h1>
              {def.mock && <MockBadge />}
            </div>
            <p className="flex flex-wrap items-center gap-x-2 gap-y-1 text-sm text-muted-foreground">
              <span>{def.label}</span>
              <span aria-hidden>·</span>
              <span>{def.gear}</span>
              {def.type && (
                <>
                  <span aria-hidden>·</span>
                  <code className="truncate rounded bg-muted px-1.5 py-0.5 font-mono text-[11px]">{def.type}</code>
                </>
              )}
            </p>
          </div>
        </div>
        {canWrite ? (
          <div className="flex shrink-0 gap-2">
            {hasEditable && <EditMetadataDialog def={def} row={row} />}
            {def.key === "licenses" && <ChangePlanDialog row={row} />}
          </div>
        ) : (
          <Tooltip>
            <TooltipTrigger asChild>
              <Badge variant="outline" className="gap-1 self-start font-normal">
                <Lock className="size-3" />
                Read-only
              </Badge>
            </TooltipTrigger>
            <TooltipContent>Product support can view every resource; only product admins change them.</TooltipContent>
          </Tooltip>
        )}
      </div>

      <div className="grid gap-6 xl:grid-cols-[1fr_340px]">
        <div className="min-w-0 space-y-6">
          <Card>
            <CardHeader>
              <CardTitle>Details</CardTitle>
              <CardDescription>
                {`Read from ${def.gear}.`}
                {hasEditable && " Fields marked editable can be changed with a reason."}
              </CardDescription>
            </CardHeader>
            <CardContent>
              <dl className="divide-y">
                {def.fields.map((f) => (
                  <div key={f.key} className="grid gap-1 py-2.5 sm:grid-cols-[11rem_1fr] sm:gap-4">
                    <dt className="flex items-center gap-1.5 text-sm text-muted-foreground">
                      {f.label}
                      {f.editable && (
                        <Badge variant="secondary" className="h-4 px-1 text-[10px] font-normal">
                          editable
                        </Badge>
                      )}
                    </dt>
                    <dd className="min-w-0 text-sm break-words">
                      <FieldValue field={f} value={row[f.key]} />
                    </dd>
                  </div>
                ))}
              </dl>
            </CardContent>
          </Card>
          {def.key === "tenants" && <Related row={row} />}
        </div>
        <aside className="space-y-6">
          <Summary def={def} row={row} />
          {hasHistory && <HistoryCard def={def} id={row.id} />}
        </aside>
      </div>
    </div>
  )
}

function Summary({ def, row }: { def: ResourceDef; row: Row }) {
  if (def.key === "elections") {
    const voted = Number(row.voted)
    const eligible = Number(row.eligible ?? 0)
    const limit = Number(row.voterLimit ?? 0)
    return (
      <Card>
        <CardHeader>
          <CardTitle>Turnout and limit</CardTitle>
          <CardDescription>Counts only. Ballot choices are never available here.</CardDescription>
        </CardHeader>
        <CardContent className="space-y-4 text-sm">
          <div className="space-y-1.5">
            <div className="flex justify-between">
              <span className="text-muted-foreground">Turnout</span>
              <span className="tabular font-medium">{percent(voted, eligible, 1)}</span>
            </div>
            <Meter value={voted} max={eligible || 1} />
            <p className="tabular text-xs text-muted-foreground">
              {number(voted)} of {number(eligible)} eligible
            </p>
          </div>
          <div className="space-y-1.5">
            <div className="flex justify-between">
              <span className="text-muted-foreground">Electorate against the limit</span>
              <span className="tabular font-medium">
                {number(eligible)} / {limit ? number(limit) : "—"}
              </span>
            </div>
            <Meter value={eligible} max={limit || 1} />
          </div>
        </CardContent>
      </Card>
    )
  }
  if (def.key === "licenses") {
    return (
      <Card>
        <CardHeader>
          <CardTitle>Usage</CardTitle>
          <CardDescription>{String(row.planName)} plan</CardDescription>
        </CardHeader>
        <CardContent className="space-y-1.5 text-sm">
          <div className="flex justify-between">
            <span className="text-muted-foreground">Active activities</span>
            <span className="tabular font-medium">
              {String(row.activeUsed)} / {String(row.activeElections)}
            </span>
          </div>
          <Meter value={Number(row.activeUsed)} max={Number(row.activeElections)} />
        </CardContent>
      </Card>
    )
  }
  if (def.key === "tenants" && row.kind === "organization" && row.plan) {
    return (
      <Card>
        <CardHeader>
          <CardTitle>Plan</CardTitle>
          <CardDescription>{String(row.plan)}</CardDescription>
        </CardHeader>
        <CardContent>
          <Button variant="outline" size="sm" asChild>
            <Link to={`/product/licenses/${row.id}`}>
              <CreditCard />
              Open licence
            </Link>
          </Button>
        </CardContent>
      </Card>
    )
  }
  return null
}

function Related({ row }: { row: Row }) {
  const children = tenants.filter((t) => t.parentId === row.id)
  const elections = useResourceList("elections")
  const own = (elections.data ?? []).filter((e) => subtree(row.id).includes(String(e.tenantId)))
  return (
    <div className="grid gap-6 lg:grid-cols-2">
      <RelatedCard title="Org units" icon={<Building2 />} empty="No org units">
        {children.map((t) => (
          <RelatedLink key={t.id} to={`/product/tenants/${t.id}`} title={t.name} sub={t.id} />
        ))}
      </RelatedCard>
      <RelatedCard title="Activities" icon={<Vote />} empty={elections.isPending ? "Loading…" : "No activities"}>
        {own.slice(0, 6).map((e) => (
          <RelatedLink
            key={e.id}
            to={`/product/elections/${e.id}`}
            title={String(e.title)}
            sub={String(e.tenant)}
            end={<StatusBadge status={e.status as ElectionStatus} />}
          />
        ))}
      </RelatedCard>
    </div>
  )
}

function RelatedCard({ title, icon, empty, children }: { title: string; icon: ReactNode; empty: string; children: ReactNode[] }) {
  return (
    <Card>
      <CardHeader>
        <CardTitle className="flex items-center gap-2 [&>svg]:size-4 [&>svg]:text-muted-foreground">
          {icon}
          {title}
          <Badge variant="secondary" className="tabular">
            {children.length}
          </Badge>
        </CardTitle>
      </CardHeader>
      <CardContent className="space-y-1">
        {children.length ? children : <p className="text-sm text-muted-foreground">{empty}</p>}
      </CardContent>
    </Card>
  )
}

function RelatedLink({ to, title, sub, end }: { to: string; title: string; sub?: string; end?: ReactNode }) {
  return (
    <Link to={to} className="-mx-2 flex items-center justify-between gap-2 rounded-md px-2 py-1.5 hover:bg-muted">
      <span className="grid min-w-0 leading-tight">
        <span className="truncate text-sm font-medium">{title}</span>
        {sub && <span className="truncate text-xs text-muted-foreground">{sub}</span>}
      </span>
      {end}
    </Link>
  )
}

function HistoryCard({ def, id }: { def: ResourceDef; id: string }) {
  const records = useResourceHistory(def.key, id).data ?? []
  return (
    <Card>
      <CardHeader>
        <CardTitle className="flex items-center gap-2">
          <History className="size-4 text-muted-foreground" />
          Product-admin changes
        </CardTitle>
      </CardHeader>
      <CardContent>
        {records.length === 0 ? (
          <p className="text-sm text-muted-foreground">No product-admin changes yet.</p>
        ) : (
          <ol className="space-y-4">
            {records.map((r) => (
              <li key={r.id} className="space-y-1 border-l-2 border-primary/30 pl-3 text-sm">
                <p className="font-medium">{r.action}</p>
                <p className="text-xs text-muted-foreground">
                  {personName(r.actorId)} · {relativeTime(r.at)}
                </p>
                <p className="text-xs italic text-muted-foreground">“{r.reason}”</p>
                {r.error && <p className="text-xs text-destructive">{r.error}</p>}
              </li>
            ))}
          </ol>
        )}
      </CardContent>
    </Card>
  )
}
