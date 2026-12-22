import { useMutation, useQuery } from "@tanstack/react-query"
import {
  ArrowLeft,
  BadgeCheck,
  Check,
  CircleAlert,
  Clock,
  Download,
  Lock,
  Pencil,
  Scale,
  ShieldCheck,
  Timer,
  Users,
  Webhook,
} from "lucide-react"
import type { ReactNode } from "react"
import { Link, useParams } from "react-router"
import { Area, AreaChart, CartesianGrid, XAxis, YAxis } from "recharts"
import { toast } from "sonner"

import { EmptyState } from "@/components/common/page-header"
import { adminApi } from "@/api/admin"
import { useLiveElection } from "@/api/live"
import { COUNTS_TURNOUT, isLive, isMock } from "@/api/mode"
import { downloadResults } from "@/api/results"
import { Markdown } from "@/components/common/markdown"
import { MockBadge } from "@/components/common/mock-badge"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card"
import { ChartContainer, ChartTooltip, ChartTooltipContent, type ChartConfig } from "@/components/ui/chart"
import { Skeleton } from "@/components/ui/skeleton"
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs"
import { LiveIndicator, SecrecyBadge, StatusBadge } from "@/features/elections/election-meta"
import { KIND, KindBadge } from "@/features/elections/kind"
import { ResultCard } from "@/features/me/results"
import { dateTime, number, relativeTime } from "@/lib/format"
import { cn } from "@/lib/utils"
import { reconciliation } from "@/mocks/admin-api"
import { webhooks } from "@/mocks/admin-data"
import { tenantById } from "@/mocks/api"
import { results } from "@/mocks/data"
import type { Election, ElectionStatus } from "@/mocks/types"

import { useAdminContext } from "../common"
import { useElection, useGroups, useStaffResults } from "../queries"
import { PrimaryElectionAction } from "./election-actions"

const STEPS: { status: ElectionStatus; label: string }[] = [
  { status: "draft", label: "Draft" },
  { status: "scheduled", label: "Scheduled" },
  { status: "open", label: "Open" },
  { status: "closed", label: "Closed" },
  { status: "released", label: "Released" },
]

export function ElectionDetailPage() {
  const { electionId = "" } = useParams()
  const { canManageElections } = useAdminContext()
  const query = useElection(electionId)
  const e = query.data

  if (query.isPending) return <Skeleton className="h-96 rounded-xl" />
  if (!e) return <EmptyState icon={<CircleAlert className="size-5" />} title="Not found" />

  const defaultTab = e.status === "closed" || e.status === "released" ? "release" : e.status === "open" ? "dashboard" : "ballot"

  return (
    <div className="space-y-6">
      <div className="space-y-4">
        <Button variant="ghost" size="sm" asChild className="-ml-2 text-muted-foreground">
          <Link to="/admin/elections">
            <ArrowLeft /> Voting
          </Link>
        </Button>
        <div className="flex flex-col gap-4 md:flex-row md:items-start md:justify-between">
          <div className="space-y-2">
            <div className="flex flex-wrap items-center gap-2">
              <StatusBadge status={e.status} />
              <KindBadge kind={e.kind} />
              <SecrecyBadge secrecy={e.secrecy} />
              {e.collection && (
                <Badge variant="outline" className="font-normal text-muted-foreground">
                  {e.collection}
                </Badge>
              )}
              {isMock("elections") && <MockBadge />}
            </div>
            <h1 className="font-heading text-2xl font-semibold tracking-tight">{e.title}</h1>
            <p className="text-sm text-muted-foreground">
              {tenantById(e.tenantId)?.name} · {dateTime(e.opensAt)} – {dateTime(e.closesAt)}
            </p>
          </div>
          <div className="flex gap-2">
            {canManageElections && e.status === "draft" && (
              <Button variant="outline" asChild>
                <Link to={`/admin/elections/${e.id}/edit`}>
                  <Pencil /> Edit
                </Link>
              </Button>
            )}
            <PrimaryElectionAction election={e} />
          </div>
        </div>
        <Lifecycle status={e.status} />
      </div>

      <Tabs defaultValue={defaultTab} key={e.status}>
        <TabsList>
          <TabsTrigger value="dashboard">Live dashboard</TabsTrigger>
          <TabsTrigger value="release">Close & release</TabsTrigger>
          <TabsTrigger value="ballot">Ballot</TabsTrigger>
          <TabsTrigger value="settings">Settings</TabsTrigger>
        </TabsList>
        <TabsContent value="dashboard" className="mt-4">
          <Dashboard election={e} />
        </TabsContent>
        <TabsContent value="release" className="mt-4">
          <CloseAndRelease election={e} />
        </TabsContent>
        <TabsContent value="ballot" className="mt-4">
          <BallotPreview election={e} />
        </TabsContent>
        <TabsContent value="settings" className="mt-4">
          <SettingsList election={e} />
        </TabsContent>
      </Tabs>
    </div>
  )
}

function Lifecycle({ status }: { status: ElectionStatus }) {
  const current = STEPS.findIndex((s) => s.status === status)
  return (
    <ol className="flex items-center gap-2 overflow-x-auto rounded-xl border bg-card p-3" aria-label="Lifecycle">
      {STEPS.map((s, i) => (
        <li key={s.status} className="flex shrink-0 items-center gap-2">
          <span
            className={cn(
              "flex size-6 items-center justify-center rounded-full border text-xs font-semibold",
              i < current && "border-primary bg-primary text-primary-foreground",
              i === current && "border-primary text-primary ring-4 ring-primary/15",
              i > current && "text-muted-foreground",
            )}
            aria-current={i === current ? "step" : undefined}
          >
            {i < current ? <Check className="size-3.5" /> : i + 1}
          </span>
          <span className={cn("text-sm", i === current ? "font-medium" : "text-muted-foreground")}>{s.label}</span>
          {i < STEPS.length - 1 && <span className={cn("mx-1 h-px w-4 xl:w-10", i < current ? "bg-primary" : "bg-border")} />}
        </li>
      ))}
    </ol>
  )
}

const turnoutConfig = { voted: { label: "Ballots", color: "var(--chart-1)" } } satisfies ChartConfig

function Dashboard({ election: e }: { election: Election }) {
  const live = useLiveElection(e)
  if (e.status === "draft" || e.status === "scheduled") {
    return (
      <EmptyState icon={<Timer className="size-5" />} title="Not open yet">
        The dashboard comes alive when voting opens {relativeTime(e.opensAt)}.
      </EmptyState>
    )
  }
  if (!COUNTS_TURNOUT) {
    return (
      <div className="space-y-6">
        <NotBuilt>Ballots are collected. The Results Engine, which counts them, is mocked here.</NotBuilt>
        <div className="grid gap-4 sm:grid-cols-2">
          <Kpi label="Eligible voters" value={number(e.eligibleCount)} icon={<Users />} hint="fixed when voting opened" />
          <EndKpi election={e} />
        </div>
      </div>
    )
  }
  const voted = live?.votedCount ?? e.votedCount
  const pct = e.eligibleCount ? (voted / e.eligibleCount) * 100 : 0
  const needed = Math.max(0, Math.ceil((e.quorumPercent / 100) * e.eligibleCount) - voted)
  const series = live?.series ?? []

  return (
    <div className="space-y-6">
      <div className="grid gap-4 sm:grid-cols-2 lg:grid-cols-4">
        <Kpi label="Ballots cast" value={number(voted)} icon={<Users />} hint={`of ${number(e.eligibleCount)} in the snapshot`} />
        <Kpi label={KIND[e.kind].turnout} value={`${pct.toFixed(1)}%`} icon={<Scale />} hint="of the eligibility snapshot" />
        <Kpi
          label={e.quorumPercent ? `Quorum (${e.quorumPercent}%)` : "Quorum"}
          value={!e.quorumPercent ? "None" : needed === 0 ? "Reached" : `${number(needed)} to go`}
          icon={needed === 0 ? <BadgeCheck className="text-success-strong" /> : <Clock />}
          hint={e.quorumPercent ? <QuorumBar pct={pct} quorum={e.quorumPercent} /> : "Any turnout counts"}
        />
        <EndKpi election={e} />
      </div>

      <Card>
        <CardHeader>
          <CardTitle className="flex items-center justify-between text-base">
            Turnout over time
            {e.status === "open" && <LiveIndicator />}
          </CardTitle>
          <CardDescription>Ballots accepted by the Ballot Box, counted by the Results Engine</CardDescription>
        </CardHeader>
        <CardContent>
          <ChartContainer config={turnoutConfig} className="aspect-auto h-64 w-full">
            <AreaChart data={series} margin={{ left: -8, right: 8 }}>
              <defs>
                <linearGradient id="turnoutFill" x1="0" y1="0" x2="0" y2="1">
                  <stop offset="0%" stopColor="var(--color-voted)" stopOpacity={0.25} />
                  <stop offset="100%" stopColor="var(--color-voted)" stopOpacity={0.02} />
                </linearGradient>
              </defs>
              <CartesianGrid vertical={false} strokeDasharray="3 3" />
              <XAxis
                dataKey="t"
                type="number"
                domain={["dataMin", "dataMax"]}
                scale="time"
                tickLine={false}
                axisLine={false}
                minTickGap={40}
                tickFormatter={(t: number) => new Date(t).toLocaleTimeString(undefined, { hour: "2-digit", minute: "2-digit" })}
              />
              <YAxis tickLine={false} axisLine={false} width={48} domain={[0, "auto"]} allowDecimals={false} />
              <ChartTooltip
                content={<ChartTooltipContent labelFormatter={(_, p) => new Date(Number(p?.[0]?.payload?.t)).toLocaleString()} />}
              />
              <Area
                dataKey="voted"
                type="monotone"
                stroke="var(--color-voted)"
                strokeWidth={2}
                fill="url(#turnoutFill)"
                isAnimationActive={false}
              />
            </AreaChart>
          </ChartContainer>
        </CardContent>
      </Card>

      {e.secrecy === "secret" ? (
        <Card>
          <CardContent className="flex items-start gap-3 text-sm">
            <Lock className="mt-0.5 size-4 shrink-0 text-muted-foreground" />
            <div>
              <p className="font-medium">Secret ballot: only turnout is shown</p>
              <p className="text-muted-foreground">
                Per-option counts are sealed until voting closes and the Results Engine reconciles the totals.
              </p>
            </div>
          </CardContent>
        </Card>
      ) : (
        <div className="grid gap-6 lg:grid-cols-2">
          {e.questions
            .filter((q) => q.method !== "rating")
            .map((q) => {
              const counts = live?.tallies?.[q.id] ?? {}
              const total = Object.values(counts).reduce((s, n) => s + n, 0)
              const top = Math.max(0, ...Object.values(counts))
              return (
                <Card key={q.id}>
                  <CardHeader>
                    <CardTitle className="text-sm">{q.title}</CardTitle>
                    <CardDescription>Live counts · open ballot</CardDescription>
                  </CardHeader>
                  <CardContent className="space-y-3">
                    {q.options.map((o) => {
                      const n = counts[o.id] ?? 0
                      return (
                        <div key={o.id} className="space-y-1">
                          <div className="flex justify-between text-sm">
                            <span className={cn(n === top && top > 0 && "font-medium")}>{o.label}</span>
                            <span className="tabular text-muted-foreground">
                              {number(n)} · {total ? ((n / total) * 100).toFixed(1) : 0}%
                            </span>
                          </div>
                          <div className="h-2 overflow-hidden rounded-full bg-muted">
                            <div
                              className={cn("h-full rounded-full transition-all duration-700", n === top ? "bg-chart-1" : "bg-chart-1/40")}
                              style={{ width: `${total ? (n / total) * 100 : 0}%` }}
                            />
                          </div>
                        </div>
                      )
                    })}
                  </CardContent>
                </Card>
              )
            })}
        </div>
      )}
    </div>
  )
}

function EndKpi({ election: e }: { election: Election }) {
  return (
    <Kpi
      label={e.status === "open" ? "Closes" : "Closed"}
      value={relativeTime(e.closesAt)}
      icon={<Timer />}
      hint={dateTime(e.closesAt)}
    />
  )
}

/** Says which part of the screen a gear in mock mode leaves out. */
function NotBuilt({ children }: { children: ReactNode }) {
  return (
    <p role="note" className="flex items-start gap-2 rounded-xl border border-dashed px-4 py-3 text-sm text-muted-foreground">
      <CircleAlert className="mt-0.5 size-4 shrink-0" /> {children}
    </p>
  )
}

function Kpi({ label, value, icon, hint }: { label: string; value: ReactNode; icon: ReactNode; hint?: ReactNode }) {
  return (
    <Card className="gap-0 py-4">
      <CardContent className="space-y-1 px-5">
        <div className="flex items-center justify-between text-xs text-muted-foreground [&_svg]:size-4">
          {label}
          {icon}
        </div>
        <p className="tabular text-2xl font-semibold tracking-tight">{value}</p>
        {hint && <div className="text-xs text-muted-foreground">{hint}</div>}
      </CardContent>
    </Card>
  )
}

function QuorumBar({ pct, quorum }: { pct: number; quorum: number }) {
  const reached = pct >= quorum
  return (
    <div className="relative mt-2" aria-hidden>
      <div className="h-1.5 overflow-hidden rounded-full bg-muted">
        <div
          className={cn("h-full rounded-full transition-all duration-700", reached ? "bg-success" : "bg-primary")}
          style={{ width: `${Math.min(100, pct)}%` }}
        />
      </div>
      <span className="absolute -top-0.5 h-2.5 w-0.5 rounded bg-foreground/60" style={{ left: `${quorum}%` }} />
    </div>
  )
}

function CloseAndRelease({ election: el }: { election: Election }) {
  if (isLive("results")) return <Release election={el} />
  return isLive("elections") ? <CloseOnly election={el} /> : <MockedRelease election={el} />
}

const count = (n: number, what: string) => `${number(n)} ${what}${n === 1 ? "" : "s"}`

/** What the comparison of the totals found. */
function comparison(totals: NonNullable<ReturnType<typeof useStaffResults>["data"]>["reconciliation"]) {
  if (!totals || totals.status === "pending") return "The ballots are being counted…"
  const { ballots, participations, counted } = totals
  if (totals.status === "matched") return `${count(ballots, "ballot")} = ${count(participations, "participation")}. Totals match.`
  return `${count(participations, "participation")}, ${count(ballots, "ballot")}, ${number(counted)} counted. The totals differ, so the results cannot be released.`
}

/** The released sums as a file, for those who run the election. */
function ExportResults({ election: el }: { election: Election }) {
  const download = useMutation({
    mutationFn: () => downloadResults(el.id),
    onError: (e) => toast.error("Could not export the results", { description: e.message }),
  })
  return (
    <Card>
      <CardContent className="flex flex-col gap-4 sm:flex-row sm:items-center sm:justify-between">
        <div>
          <p className="font-medium">Export results</p>
          <p className="text-sm text-muted-foreground">The totals of every option as a CSV file, without voters or single ballots.</p>
        </div>
        <Button variant="outline" onClick={() => download.mutate()} disabled={download.isPending}>
          <Download /> Download CSV
        </Button>
      </CardContent>
    </Card>
  )
}

function Release({ election: el }: { election: Election }) {
  const { canManageElections } = useAdminContext()
  const { data } = useStaffResults(el)
  const closed = el.status === "closed" || el.status === "released"
  const totals = data?.reconciliation
  const matched = totals?.status === "matched"
  const result = data?.result
  const pct = result?.eligible ? (result.turnout / result.eligible) * 100 : 0
  return (
    <div className="space-y-4">
      <div className="grid gap-4 md:grid-cols-3">
        <CloseStep election={el} />
        <StepCard
          n={2}
          done={matched}
          warn={totals?.status === "mismatched"}
          title="Reconcile totals"
          body={closed ? comparison(totals) : "After closing, the Results Engine checks every ballot against a participation."}
          icon={<ShieldCheck />}
        />
        <StepCard
          n={3}
          done={matched && !!result?.quorumReached}
          warn={matched && !result?.quorumReached}
          title={el.quorumPercent ? `Quorum ${el.quorumPercent}%` : "No quorum"}
          body={
            !matched
              ? `Currently ${pct.toFixed(1)}% turnout.`
              : result?.quorumReached
                ? `Reached with ${pct.toFixed(1)}% turnout.`
                : `Not reached: ${pct.toFixed(1)}% turnout. Results can still be released, marked as inquorate.`
          }
        />
      </div>
      {el.status !== "released" && (
        <Card>
          <CardContent className="flex flex-col gap-4 sm:flex-row sm:items-center sm:justify-between">
            <div>
              <p className="font-medium">{matched ? "Ready to release" : closed ? "Not ready to release" : "Release comes after closing"}</p>
              <p className="text-sm text-muted-foreground">Releasing shows the results to voters.</p>
            </div>
            {matched && <PrimaryElectionAction election={el} />}
          </CardContent>
        </Card>
      )}
      {matched && result && <ResultCard election={el} result={result} />}
      {el.status === "released" && matched && canManageElections && <ExportResults election={el} />}
      {el.status === "released" && isLive("notifications") && <SentToWebhooks election={el} />}
    </div>
  )
}

function CloseStep({ election: el }: { election: Election }) {
  const closed = el.status === "closed" || el.status === "released"
  return (
    <StepCard
      n={1}
      done={closed}
      title="Close voting"
      body={closed ? `Closed ${relativeTime(el.closesAt)}. No more ballots are accepted.` : `Voting is ${el.status}; it closes ${relativeTime(el.closesAt)} or when you close it.`}
    />
  )
}

function CloseOnly({ election: el }: { election: Election }) {
  return (
    <div className="space-y-4">
      <CloseStep election={el} />
      <NotBuilt>The Results Engine, which counts the ballots, is mocked here: an activity ends with its closing.</NotBuilt>
    </div>
  )
}

function MockedRelease({ election: el }: { election: Election }) {
  const rec = reconciliation(el)
  const closed = el.status === "closed" || el.status === "released"
  const released = el.status === "released"
  const result = results.find((r) => r.electionId === el.id)
  const hooks = webhooks.filter((w) => w.events.includes("results.released"))

  return (
    <div className="space-y-4">
      <div className="grid gap-4 md:grid-cols-3">
        <CloseStep election={el} />
        <StepCard
          n={2}
          done={closed}
          title="Reconcile totals"
          body={
            closed
              ? `${number(rec.ballots)} ballots = ${number(rec.participations)} participations. Totals match.`
              : "After closing, the Results Engine checks every ballot against a participation."
          }
          icon={<ShieldCheck />}
        />
        <StepCard
          n={3}
          done={closed && rec.quorumReached}
          warn={closed && !rec.quorumReached}
          title={`Quorum ${el.quorumPercent}%`}
          body={
            closed
              ? rec.quorumReached
                ? `Reached with ${rec.turnoutPercent.toFixed(1)}% turnout.`
                : `Not reached: ${rec.turnoutPercent.toFixed(1)}% turnout. Results can still be released, marked as inquorate.`
              : `Currently ${rec.turnoutPercent.toFixed(1)}% turnout.`
          }
        />
      </div>

      {released && result ? (
        <div className="space-y-4">
          <ResultCard election={el} result={result} />
          <SentToWebhooks election={el} />
        </div>
      ) : (
        <Card>
          <CardContent className="flex flex-col gap-4 sm:flex-row sm:items-center sm:justify-between">
            <div>
              <p className="font-medium">{closed ? "Ready to release" : "Release comes after closing"}</p>
              <p className="text-sm text-muted-foreground">
                Releasing shows the results to voters and sends them to {hooks.length} webhook{hooks.length === 1 ? "" : "s"}.
              </p>
            </div>
            <PrimaryElectionAction election={el} />
          </CardContent>
        </Card>
      )}
    </div>
  )
}

/** Where the released results went. */
function SentToWebhooks({ election: el }: { election: Election }) {
  const { org, isAdmin } = useAdminContext()
  const history = useQuery({
    queryKey: ["admin", "deliveries", org.id],
    queryFn: () => adminApi.deliveries(org.id),
    enabled: isAdmin || isMock("notifications"),
  })
  const sent = history.data?.filter((d) => d.electionId === el.id && d.event === "results.released")
  if (!sent) return null
  return (
    <Card>
      <CardHeader>
        <CardTitle className="flex items-center gap-2 text-base">
          <Webhook className="size-4" /> Sent to webhooks
        </CardTitle>
        <CardDescription>The totals, signed with secrets from CredStore</CardDescription>
      </CardHeader>
      <CardContent className="space-y-2">
        {sent.length === 0 && <p className="text-sm text-muted-foreground">No webhook asked for released results.</p>}
        {sent.map((d) => (
          <div key={d.id} className="flex items-center justify-between rounded-lg border px-3 py-2 text-sm">
            <span>{d.webhook ?? webhooks.find((h) => h.id === d.webhookId)?.name}</span>
            <Badge
              variant="secondary"
              className={cn("font-mono", d.outcome === "delivered" && "bg-success/12 text-success-strong", d.outcome === "failed" && "bg-destructive/10 text-destructive")}
            >
              {d.status}
            </Badge>
          </div>
        ))}
      </CardContent>
    </Card>
  )
}

function StepCard({ n, done, warn, title, body, icon }: { n: number; done: boolean; warn?: boolean; title: string; body: string; icon?: ReactNode }) {
  return (
    <Card className={cn("gap-2 py-4", done && "border-success/40", warn && "border-warning/60")}>
      <CardContent className="space-y-2 px-5">
        <div className="flex items-center gap-2">
          <span
            className={cn(
              "flex size-6 items-center justify-center rounded-full text-xs font-semibold [&>svg]:size-3.5",
              done ? "bg-success text-white" : warn ? "bg-warning text-black" : "bg-muted text-muted-foreground",
            )}
          >
            {done ? <Check /> : warn ? <CircleAlert /> : icon ? icon : n}
          </span>
          <p className="text-sm font-medium">{title}</p>
        </div>
        <p className="text-sm text-muted-foreground">{body}</p>
      </CardContent>
    </Card>
  )
}

function BallotPreview({ election: e }: { election: Election }) {
  const METHOD = { single: "Single choice", multiple: "Multiple choice", rating: "Rating" }
  return (
    <div className="space-y-4">
      {e.questions.map((q, i) => (
        <Card key={q.id}>
          <CardHeader>
            <CardDescription>
              Question {i + 1} · {METHOD[q.method]}
              {q.maxChoices ? ` · up to ${q.maxChoices}` : ""}
              {q.method === "rating" ? ` · 1–${q.scale ?? 5}` : ""}
            </CardDescription>
            <CardTitle className="text-base">{q.title}</CardTitle>
          </CardHeader>
          <CardContent className="space-y-4">
            {q.description && <Markdown>{q.description}</Markdown>}
            <ul className="grid gap-2 sm:grid-cols-2">
              {q.options.map((o) => (
                <li key={o.id} className="rounded-lg border px-3 py-2 text-sm">
                  {o.label}
                  {o.description && <span className="block text-xs text-muted-foreground">{o.description}</span>}
                </li>
              ))}
            </ul>
          </CardContent>
        </Card>
      ))}
    </div>
  )
}

function SettingsList({ election: e }: { election: Election }) {
  const groups = useGroups()
  const rows: [string, ReactNode][] = [
    ["Type", KIND[e.kind].label],
    ["Organization", tenantById(e.tenantId)?.name],
    ...(e.collection ? ([["Collection", e.collection]] as [string, ReactNode][]) : []),
    ["Voting window", `${dateTime(e.opensAt)} – ${dateTime(e.closesAt)}`],
    [
      "Sent to",
      e.groupIds.length ? (
        <span className="flex flex-wrap gap-1">
          {e.groupIds.map((g) => (
            <Badge key={g} variant="secondary">
              {groups.data?.find((x) => x.id === g)?.name ?? "…"}
            </Badge>
          ))}
        </span>
      ) : (
        "No groups yet"
      ),
    ],
    ["Eligibility snapshot", e.status === "draft" || e.status === "scheduled" ? `${number(e.eligibleCount)} members now; frozen at opening` : `${number(e.eligibleCount)} voters, frozen at opening`],
    ["Quorum", e.quorumPercent ? `${e.quorumPercent}% turnout` : "None"],
    ["Ballot", e.secrecy === "secret" ? "Secret — choices stored apart from participation" : "Open — voters can see their own answers"],
    ["Results", e.resultsVisibility === "live" ? "Live while voting runs" : "After release by a manager"],
  ]
  return (
    <Card className="py-2">
      <CardContent className="px-0">
        <dl className="divide-y">
          {rows.map(([k, v]) => (
            <div key={k} className="grid gap-1 px-6 py-3 text-sm sm:grid-cols-3">
              <dt className="text-muted-foreground">{k}</dt>
              <dd className="sm:col-span-2">{v}</dd>
            </div>
          ))}
        </dl>
      </CardContent>
    </Card>
  )
}
