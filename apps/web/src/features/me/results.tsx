import { BadgeCheck, Crown, Download, Star, Trophy } from "lucide-react"

import { useEffect } from "react"
import { useLocation } from "react-router"

import { LATEST_RESULTS } from "@/api/ballots"
import { isMock } from "@/api/mode"
import { EmptyState, PageHeader } from "@/components/common/page-header"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import { Card, CardAction, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card"
import { Separator } from "@/components/ui/separator"
import { Skeleton } from "@/components/ui/skeleton"
import { LiveIndicator, SecrecyBadge } from "@/features/elections/election-meta"
import { KIND, KindBadge } from "@/features/elections/kind"
import { date, number, percent } from "@/lib/format"
import { cn } from "@/lib/utils"
import { tenantById } from "@/api/directory"
import type { Election, ElectionResult, Question, QuestionResult } from "@/api/types"

import { useFollowedElections, useLiveResult, useMyResults } from "./queries"

export function ResultsPage() {
  const results = useMyResults()
  const followed = useFollowedElections()
  const { hash } = useLocation()
  const isLoaded = !results.isPending
  // Mails link to one election; its card is there once the results are.
  useEffect(() => {
    if (isLoaded && hash) document.getElementById(hash.slice(1))?.scrollIntoView()
  }, [hash, isLoaded])

  return (
    <div className="space-y-6">
      <PageHeader
        title="Results"
        description={isMock("results") ? "Released results of elections, polls and surveys you were eligible for. New releases appear here live." : `The latest ${LATEST_RESULTS} released results of elections, polls and surveys you were eligible for. New releases appear here live.`}
        mock={isMock("results")}
      />
      {followed.data?.map((election) => <LiveResult key={election.id} election={election} />)}
      {results.isPending ? (
        <Skeleton className="h-80 rounded-xl" />
      ) : results.data?.length === 0 ? (
        <EmptyState icon={<Trophy className="size-5" />} title="No results yet">
          Results appear once a voting manager releases them.
        </EmptyState>
      ) : (
        <div className="space-y-6">
          {results.data?.map(({ election, result }) => (
            <ResultCard key={election.id} election={election} result={result} />
          ))}
        </div>
      )}
    </div>
  )
}

/** The results of an open election that shows them while voting runs. */
function LiveResult({ election }: { election: Election }) {
  const { data: result } = useLiveResult(election)
  return result && <ResultCard election={election} result={result} />
}

export function ResultCard({ election: e, result: r }: { election: Election; result: ElectionResult }) {
  const eligible = r.eligible ?? e.eligibleCount
  const isRunning = e.status === "open"
  return (
    <Card id={e.id} className="scroll-mt-20">
      <CardHeader>
        <CardTitle className="text-lg">{e.title}</CardTitle>
        <CardDescription>
          {tenantById(e.tenantId)?.name} · {stageText(e, r)}
        </CardDescription>
        {isRunning && (
          <CardAction>
            <LiveIndicator />
          </CardAction>
        )}
        {isMock("results") && <CardAction>
          <Button variant="outline" size="sm">
            <Download />
            Export
          </Button>
        </CardAction>}
      </CardHeader>
      <CardContent className="space-y-6">
        <div data-slot="metrics" className="grid grid-cols-2 gap-4 rounded-lg border bg-muted/30 p-4 sm:grid-cols-4">
          <Metric label={KIND[e.kind].turnout} value={percent(r.turnout, eligible, 1)} />
          <Metric label="Ballots" value={number(r.turnout)} />
          <Metric label="Eligible" value={number(eligible)} />
          <div data-slot="metric">
            <p className="text-xs text-muted-foreground">Quorum{e.quorumPercent > 0 && ` (${e.quorumPercent}%)`}</p>
            <p className={cn("mt-0.5 flex items-center gap-1 text-sm font-semibold", r.quorumReached && "text-success-strong")}>
              {r.quorumReached && <BadgeCheck className="size-4" />}
              {r.quorumReached ? "Reached" : isRunning ? "Not yet" : "Not reached"}
            </p>
          </div>
        </div>
        <div className="flex flex-wrap gap-2">
          <KindBadge kind={e.kind} />
          <SecrecyBadge secrecy={e.secrecy} />
          {!isRunning && (
            <Badge variant="outline" className="text-muted-foreground">
              Totals reconciled
            </Badge>
          )}
        </div>
        {r.suppressed && (
          <p role="note" className="text-sm text-muted-foreground">
            Too few secret ballots were cast to show the counts without revealing who chose what.
          </p>
        )}
        {e.questions.map((q, i) => {
          const qr = r.questions.find((x) => x.questionId === q.id)
          if (!qr) return null
          return (
            <div key={q.id} className="space-y-3">
              {i > 0 && <Separator />}
              <p className="text-sm font-medium">{q.title}</p>
              {q.method === "rating" ? <RatingResult question={q} result={qr} /> : <TallyResult question={q} result={qr} />}
            </div>
          )
        })}
      </CardContent>
    </Card>
  )
}

function stageText(e: Election, r: ElectionResult): string {
  if (r.releasedAt) return `released ${date(r.releasedAt)}`
  return e.status === "open" ? "counted so far, voting is still open" : "not released: voters do not see this yet"
}

function Metric({ label, value }: { label: string; value: string }) {
  return (
    <div data-slot="metric">
      <p className="text-xs text-muted-foreground">{label}</p>
      <p className="tabular mt-0.5 text-lg font-semibold tracking-tight">{value}</p>
    </div>
  )
}

function TallyResult({ question: q, result }: { question: Question; result: QuestionResult }) {
  const total = result.tallies.reduce((s, t) => s + t.count, 0)
  const sorted = [...result.tallies].sort((a, b) => b.count - a.count)
  const top = sorted[0]?.count ?? 0
  return (
    <ul data-slot="tally" className="space-y-2.5">
      {sorted.map((t) => {
        const winner = t.count === top && top > 0
        return (
          <li key={t.optionId} data-slot="tally-row" data-winner={winner || undefined} className="space-y-1">
            <div className="flex items-center justify-between text-sm">
              <span className={cn("flex items-center gap-1.5", winner && "font-semibold")}>
                {winner && <Crown className="size-3.5 text-chart-3" />}
                {q.options.find((o) => o.id === t.optionId)?.label}
              </span>
              <span className="tabular text-muted-foreground">
                {number(t.count)} · <span className="font-medium text-foreground">{percent(t.count, total, 1)}</span>
              </span>
            </div>
            <div data-slot="tally-track" className="h-2.5 overflow-hidden rounded-full bg-muted">
              <div
                data-slot="tally-bar"
                className={cn("h-full rounded-full transition-all", winner ? "bg-primary" : "bg-primary/35")}
                style={{ width: `${total ? (t.count / total) * 100 : 0}%` }}
              />
            </div>
          </li>
        )
      })}
    </ul>
  )
}

function RatingResult({ question: q, result }: { question: Question; result: QuestionResult }) {
  const scale = q.scale ?? 5
  const sorted = [...(result.averages ?? [])].sort((a, b) => b.average - a.average)
  return (
    <ul className="grid gap-3 sm:grid-cols-2">
      {sorted.map((a, i) => (
        <li key={a.optionId} className={cn("rounded-lg border p-3", i === 0 && "border-primary/40 bg-primary/5")}>
          <div className="flex items-center justify-between">
            <span className="text-sm font-medium">{q.options.find((o) => o.id === a.optionId)?.label}</span>
            <span className="tabular flex items-center gap-1 text-sm font-semibold">
              <Star className="size-3.5 fill-chart-3 text-chart-3" />
              {a.average.toFixed(1)}
              <span className="font-normal text-muted-foreground">/ {scale}</span>
            </span>
          </div>
          <div className="mt-2 h-1.5 overflow-hidden rounded-full bg-muted">
            <div className="h-full rounded-full bg-chart-3" style={{ width: `${(a.average / scale) * 100}%` }} />
          </div>
        </li>
      ))}
    </ul>
  )
}
