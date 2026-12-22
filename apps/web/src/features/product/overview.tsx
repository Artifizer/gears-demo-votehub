import { Building2, UserPlus, Users, Vote } from "lucide-react"
import { Link } from "react-router"
import { Bar, BarChart, CartesianGrid, LabelList, XAxis, YAxis } from "recharts"

import { isMock } from "@/api/mode"
import { PageHeader } from "@/components/common/page-header"
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card"
import { ChartContainer, ChartTooltip, ChartTooltipContent, type ChartConfig } from "@/components/ui/chart"
import { Skeleton } from "@/components/ui/skeleton"
import { StatCard, personName } from "@/features/admin/common"
import { GuideLink } from "@/features/guide/guide-page"
import { number, relativeTime } from "@/lib/format"

import { useProductAudit, useProductOverview } from "./queries"
import { REGISTRY } from "./registry"

const ballotsConfig = { ballots: { label: "Ballots", color: "var(--chart-1)" } } satisfies ChartConfig
const signupsConfig = { signups: { label: "Sign-ups", color: "var(--chart-1)" } } satisfies ChartConfig
const plansConfig = { accounts: { label: "Accounts", color: "var(--chart-1)" } } satisfies ChartConfig

const dayTick = (d: string) => new Date(d).toLocaleDateString(undefined, { month: "short", day: "numeric" })
const dayLabel = (d: unknown) => new Date(String(d)).toLocaleDateString(undefined, { dateStyle: "medium" })

/** Product overview across every tenant (VH-SA-001). */
export function ProductOverviewPage() {
  const { data } = useProductOverview()
  const audit = useProductAudit()
  const total = (k: "ballots" | "signups") => data?.series.reduce((s, d) => s + d[k], 0) ?? 0

  return (
    <div className="space-y-6">
      <PageHeader title="Overview" description="VoteHub across every tenant, last 30 days." mock={isMock("product-admin")} actions={<GuideLink panel="product" />} />

      <div className="grid gap-4 sm:grid-cols-2 xl:grid-cols-4">
        <StatCard label="Accounts" icon={<Building2 />} value={data && number(data.tenants)} hint={data && `${data.units} units below them`} />
        <StatCard label="Users" icon={<Users />} value={data && number(data.users)} hint="Across all tenants" />
        <StatCard
          label="Activities"
          icon={<Vote />}
          value={data && `${data.electionsActive} / ${data.electionsTotal}`}
          hint="Active (scheduled or open) / total"
        />
        <StatCard label="Sign-ups" icon={<UserPlus />} value={data && number(total("signups"))} hint="New organizations, last 30 days" />
      </div>

      <div className="grid gap-6 xl:grid-cols-2">
        <SeriesCard title="Ballots per day" description={data && `${number(total("ballots"))} ballots in 30 days`} config={ballotsConfig} dataKey="ballots" data={data?.series} />
        <SeriesCard title="Sign-ups per day" description="New organizations, by the day they were created" config={signupsConfig} dataKey="signups" data={data?.series} />
      </div>

      <div className="grid gap-6 xl:grid-cols-[1fr_1.4fr]">
        <Card>
          <CardHeader>
            <CardTitle>Accounts per plan</CardTitle>
            <CardDescription>Organizations on each licence plan</CardDescription>
          </CardHeader>
          <CardContent>
            {data ? (
              <ChartContainer config={plansConfig} className="aspect-auto h-44 w-full">
                <BarChart data={data.perPlan} layout="vertical" margin={{ left: 8, right: 32 }}>
                  <XAxis type="number" hide allowDecimals={false} />
                  <YAxis type="category" dataKey="plan" tickLine={false} axisLine={false} width={112} />
                  <ChartTooltip cursor={false} content={<ChartTooltipContent hideIndicator />} />
                  <Bar dataKey="accounts" fill="var(--color-accounts)" radius={4} barSize={22}>
                    <LabelList dataKey="accounts" position="right" className="fill-foreground tabular" fontSize={12} />
                  </Bar>
                </BarChart>
              </ChartContainer>
            ) : (
              <Skeleton className="h-44" />
            )}
          </CardContent>
        </Card>

        <Card>
          <CardHeader>
            <CardTitle>Recent product-admin changes</CardTitle>
            <CardDescription>
              Every write is audited with a reason ·{" "}
              <Link to="/product/audit" className="text-primary hover:underline">
                Open audit
              </Link>
            </CardDescription>
          </CardHeader>
          <CardContent className="space-y-3">
            {audit.data?.slice(0, 4).map((r) => (
              <Link key={r.id} to={`/product/${r.resource}/${r.resourceId}`} className="-mx-2 block rounded-md px-2 py-1.5 hover:bg-muted">
                <p className="text-sm">
                  <span className="font-medium">{personName(r.actorId)}</span> {r.action.toLowerCase()} on{" "}
                  <span className="font-medium">{r.label}</span>
                </p>
                <p className="truncate text-xs text-muted-foreground">
                  {relativeTime(r.at)} · “{r.reason}”
                </p>
              </Link>
            )) ?? <Skeleton className="h-40" />}
          </CardContent>
        </Card>
      </div>

      <div>
        <h2 className="mb-3 text-sm font-medium text-muted-foreground">Registered admin resources</h2>
        <div className="grid gap-3 sm:grid-cols-2 xl:grid-cols-3">
          {REGISTRY.map((r) => (
            <Link key={r.key} to={`/product/${r.key}`} className="group flex items-center gap-3 rounded-xl border bg-card p-4 transition-colors hover:border-primary/40">
              <span className="flex size-9 items-center justify-center rounded-lg bg-primary/10 text-primary">
                <r.icon className="size-4" />
              </span>
              <span className="grid leading-tight">
                <span className="font-medium group-hover:underline">{r.plural}</span>
                <span className="text-xs text-muted-foreground">{r.gear}</span>
              </span>
            </Link>
          ))}
        </div>
      </div>
    </div>
  )
}

function SeriesCard({
  title,
  description,
  config,
  dataKey,
  data,
}: {
  title: string
  description?: string
  config: ChartConfig
  dataKey: "ballots" | "signups"
  data?: { day: string; ballots: number; signups: number }[]
}) {
  return (
    <Card>
      <CardHeader>
        <CardTitle>{title}</CardTitle>
        <CardDescription>{description ?? "\u00a0"}</CardDescription>
      </CardHeader>
      <CardContent>
        {data ? (
          <ChartContainer config={config} className="aspect-auto h-56 w-full">
            <BarChart data={data} margin={{ left: -12, right: 4 }}>
              <CartesianGrid vertical={false} strokeDasharray="3 3" />
              <XAxis dataKey="day" tickLine={false} axisLine={false} tickMargin={8} minTickGap={24} tickFormatter={dayTick} />
              <YAxis tickLine={false} axisLine={false} width={52} tickFormatter={(v: number) => number(v)} />
              <ChartTooltip cursor={{ fillOpacity: 0.4 }} content={<ChartTooltipContent labelFormatter={dayLabel} />} />
              <Bar dataKey={dataKey} fill={`var(--color-${dataKey})`} radius={[4, 4, 0, 0]} />
            </BarChart>
          </ChartContainer>
        ) : (
          <Skeleton className="h-56" />
        )}
      </CardContent>
    </Card>
  )
}
