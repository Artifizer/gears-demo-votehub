import { ArrowRight, BarChart3, CircleDot, Plus, Users, Vote } from "lucide-react"
import type { ReactNode } from "react"
import { Link } from "react-router"
import { Bar, BarChart, CartesianGrid, XAxis, YAxis } from "recharts"

import { useLiveElection } from "@/api/live"
import { COUNTS_TURNOUT, HAS_AUDIT, isLive, isMock } from "@/api/mode"
import { MockBadge } from "@/components/common/mock-badge"
import { PageHeader, SectionTitle } from "@/components/common/page-header"
import { Button } from "@/components/ui/button"
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card"
import { ChartContainer, ChartTooltip, ChartTooltipContent, type ChartConfig } from "@/components/ui/chart"
import { LiveIndicator, StatusBadge } from "@/features/elections/election-meta"
import { GuideLink } from "@/features/guide/guide-page"
import { number, percent, relativeTime } from "@/lib/format"
import type { Election } from "@/api/types"

import { Meter, StatCard, personName, useAdminContext } from "./common"
import { useAudit, useBallotsPerDay, useElections, useLicense } from "./queries"

const chartConfig = { ballots: { label: "Ballots", color: "var(--chart-1)" } } satisfies ChartConfig

export function AdminOverviewPage() {
  const { org, canManageElections } = useAdminContext()
  const elections = useElections()
  const license = useLicense()

  const list = elections.data ?? []
  const open = list.filter((e) => e.status === "open")
  const finished = list.filter((e) => e.status === "released" || e.status === "closed")
  const avgTurnout = finished.length ? finished.reduce((s, e) => s + (e.eligibleCount ? e.votedCount / e.eligibleCount : 0), 0) / finished.length : 0
  const perDay = useBallotsPerDay()
  const lic = license.data

  return (
    <div className="space-y-8">
      <PageHeader
        title="Overview"
        description={`Voting and usage for ${org.name}.`}
        mock={isMock("elections")}
        actions={
          <>
            <GuideLink panel="admin" />
            {canManageElections && (
              <Button asChild>
                <Link to="/admin/elections/new">
                  <Plus /> New
                </Link>
              </Button>
            )}
          </>
        }
      />

      <div className="grid gap-4 sm:grid-cols-2 lg:grid-cols-4">
        <StatCard
          label="Active activities"
          icon={<CircleDot />}
          value={lic ? `${lic.usage.activeElections} of ${lic.plan.activeElections}` : undefined}
          hint="Open or scheduled, across the account"
        >
          {lic && <Meter value={lic.usage.activeElections} max={lic.plan.activeElections} className="mt-2" />}
        </StatCard>
        <StatCard
          label="Ballots, last 30 days"
          icon={<Vote />}
          value={perDay.isError ? "—" : perDay.data && number(perDay.data.reduce((sum, d) => sum + d.ballots, 0))}
          hint="In every activity you may follow"
        />
        <StatCard label={isLive("results") ? "Average turnout" : <Mocked>Average turnout</Mocked>} icon={<BarChart3 />} value={elections.data ? percent(avgTurnout, 1, 1) : undefined} hint="Closed and released" />
        <StatCard
          label="Largest electorate"
          icon={<Users />}
          value={lic ? number(lic.usage.largestElection) : undefined}
          hint={lic ? `of ${number(lic.plan.votersPerElection)} voters allowed by ${lic.plan.name}` : undefined}
        >
          {lic && <Meter value={lic.usage.largestElection} max={lic.plan.votersPerElection} className="mt-2" />}
        </StatCard>
      </div>

      <div className="grid gap-6 lg:grid-cols-5">
        <Card className="lg:col-span-3">
          <CardHeader>
            <CardTitle className="text-base">Ballots per day</CardTitle>
            <CardDescription>{perDay.isError ? perDay.error.message : "In every activity you may follow, last 30 days"}</CardDescription>
          </CardHeader>
          <CardContent>
            <ChartContainer config={chartConfig} className="aspect-auto h-60 w-full">
              <BarChart data={perDay.data ?? []} margin={{ left: -12, right: 4 }}>
                <CartesianGrid vertical={false} strokeDasharray="3 3" />
                <XAxis
                  dataKey="day"
                  tickLine={false}
                  axisLine={false}
                  minTickGap={28}
                  tickFormatter={(d: string) => new Date(d).toLocaleDateString(undefined, { day: "numeric", month: "short" })}
                />
                <YAxis tickLine={false} axisLine={false} width={44} allowDecimals={false} />
                <ChartTooltip
                  cursor={{ fill: "var(--muted)" }}
                  content={<ChartTooltipContent labelFormatter={(d) => new Date(String(d)).toLocaleDateString(undefined, { dateStyle: "medium" })} />}
                />
                <Bar dataKey="ballots" fill="var(--color-ballots)" radius={[4, 4, 0, 0]} />
              </BarChart>
            </ChartContainer>
          </CardContent>
        </Card>

        <Card className="lg:col-span-2">
          <CardHeader>
            <CardTitle className="flex items-center justify-between text-base">
              Open now {COUNTS_TURNOUT && <LiveIndicator />}
            </CardTitle>
            <CardDescription>{COUNTS_TURNOUT ? "Turnout against quorum, updating live" : "Ballots are collected; turnout is not counted here"}</CardDescription>
          </CardHeader>
          <CardContent className="space-y-4">
            {open.length === 0 && <p className="text-sm text-muted-foreground">Nothing is open for voting.</p>}
            {open.map((e) => (
              <LiveTurnoutRow key={e.id} election={e} />
            ))}
          </CardContent>
        </Card>
      </div>

      {HAS_AUDIT && <RecentActivity />}
    </div>
  )
}

function RecentActivity() {
  const auditLog = useAudit()
  return (
    <section className="space-y-3">
      <SectionTitle
        action={
          <Button variant="link" size="sm" asChild className="h-auto p-0">
            <Link to="/admin/audit">
              Audit log <ArrowRight />
            </Link>
          </Button>
        }
      >
        <Mocked>Recent activity</Mocked>
      </SectionTitle>
      <Card className="py-2">
        <CardContent className="divide-y px-0">
          {auditLog.data?.slice(0, 6).map((a) => (
            <div key={a.id} className="flex items-center gap-3 px-6 py-2.5 text-sm">
              <span className="w-28 shrink-0 text-xs text-muted-foreground">{relativeTime(a.at)}</span>
              <span className="min-w-0 flex-1 truncate">
                <span className="font-medium">{personName(a.actorId)}</span>{" "}
                <span className="text-muted-foreground">{a.action.toLowerCase()}</span> {a.target}
              </span>
            </div>
          ))}
        </CardContent>
      </Card>
    </section>
  )
}

/** A heading of data that still comes from the mock when the elections are real. */
function Mocked({ children }: { children: ReactNode }) {
  return (
    <span className="flex items-center gap-2">
      {children} {!isMock("elections") && <MockBadge compact />}
    </span>
  )
}

function LiveTurnoutRow({ election: e }: { election: Election }) {
  const live = useLiveElection(e)
  const voted = live?.votedCount ?? e.votedCount
  const pct = e.eligibleCount ? (voted / e.eligibleCount) * 100 : 0
  return (
    <Link to={`/admin/elections/${e.id}`} className="block space-y-1.5 rounded-lg p-2 -m-2 transition-colors hover:bg-muted/50">
      <div className="flex items-center justify-between gap-2">
        <span className="truncate text-sm font-medium">{e.title}</span>
        <StatusBadge status={e.status} />
      </div>
      {COUNTS_TURNOUT && <div className="relative">
        <div className="h-2 overflow-hidden rounded-full bg-muted">
          <div className="h-full rounded-full bg-primary transition-all duration-700" style={{ width: `${pct}%` }} />
        </div>
        {e.quorumPercent > 0 && <span className="absolute -top-0.5 h-3 w-0.5 rounded bg-foreground/60" style={{ left: `${e.quorumPercent}%` }} title={`Quorum ${e.quorumPercent}%`} />}
      </div>}
      <p className="tabular text-xs text-muted-foreground">
        {COUNTS_TURNOUT
          ? `${number(voted)} of ${number(e.eligibleCount)} · ${pct.toFixed(1)}%${e.quorumPercent ? ` · quorum ${e.quorumPercent}%` : ""}`
          : `${number(e.eligibleCount)} may vote · closes ${relativeTime(e.closesAt)}`}
      </p>
    </Link>
  )
}
