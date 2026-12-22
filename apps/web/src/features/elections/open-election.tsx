import { ArrowRight, ListChecks } from "lucide-react"
import type { CSSProperties } from "react"
import { Link } from "react-router"

import { Button } from "@/components/ui/button"
import { Card, CardContent, CardDescription, CardFooter, CardHeader, CardTitle } from "@/components/ui/card"
import { Progress } from "@/components/ui/progress"
import { SecrecyBadge, StatusBadge } from "@/features/elections/election-meta"
import { KIND, KindBadge } from "@/features/elections/kind"
import { number, percent, percentParts, relativeTime } from "@/lib/format"
import { cn } from "@/lib/utils"
import { tenantById } from "@/api/directory"
import type { Election } from "@/api/types"
import { useSkin } from "@/skins/skin-provider"

/** An election waiting for the user's vote, in the form the skin asks for. */
export function OpenElection({ election }: { election: Election }) {
  const { skin } = useSkin()
  return skin.elections === "card" ? <ElectionCard election={election} /> : <FlatElection election={election} />
}

const isUrgent = (e: Election) => new Date(e.closesAt).getTime() - Date.now() < 72 * 3_600_000
const questionCount = (e: Election) => `${e.questions.length} ${e.questions.length === 1 ? "question" : "questions"}`
/** The server tells voters neither the questions nor the turnout before the ballot opens. */
const hasDetails = (e: Election) => e.questions.length > 0

/** Every part is a direct child, so a skin can place it anywhere with CSS grid. */
function FlatElection({ election: e }: { election: Election }) {
  return (
    <article data-slot="election">
      <div data-slot="election-tags">
        <StatusBadge status={e.status} />
        <KindBadge kind={e.kind} />
        <SecrecyBadge secrecy={e.secrecy} />
      </div>
      <h3 data-slot="election-title">{e.title}</h3>
      <p data-slot="election-description">{e.description}</p>
      {hasDetails(e) && (
        <>
          <p data-slot="election-meta">
            {tenantById(e.tenantId)?.name}, {questionCount(e)}
          </p>
          <Turnout label={KIND[e.kind].turnout} voted={e.votedCount} eligible={e.eligibleCount} quorum={e.quorumPercent} />
        </>
      )}
      <div data-slot="election-actions">
        <span data-slot="election-due" data-urgent={isUrgent(e) || undefined}>
          Closes {relativeTime(e.closesAt)}
        </span>
        <Button asChild>
          <Link to={`/vote/${e.id}`} aria-label={`${KIND[e.kind].invite} in ${e.title}`}>
            {KIND[e.kind].invite} <ArrowRight />
          </Link>
        </Button>
      </div>
    </article>
  )
}

/** Turnout with its quorum mark. Skins draw it as a bar, a ring or a giant number. */
function Turnout({ label, voted, eligible, quorum }: { label: string; voted: number; eligible: number; quorum: number }) {
  const value = eligible ? Math.round((voted / eligible) * 100) : 0
  return (
    <div data-slot="turnout" style={{ "--value": value, "--quorum": quorum } as CSSProperties}>
      <span data-slot="turnout-label">{label}</span>
      <span data-slot="turnout-value">
        {percentParts(voted, eligible).map((p) =>
          p.type === "percentSign" ? <small key={p.type}>{p.value}</small> : p.value,
        )}
      </span>
      <span data-slot="turnout-count">
        {number(voted)} of {number(eligible)}
      </span>
      <span data-slot="turnout-meter" title={`Quorum ${quorum}%`} aria-hidden />
    </div>
  )
}

function ElectionCard({ election: e }: { election: Election }) {
  const turnout = e.votedCount / e.eligibleCount

  return (
    <Card className="group relative overflow-hidden transition-shadow hover:shadow-md">
      <div className="absolute inset-x-0 top-0 h-1 bg-gradient-to-r from-primary/80 via-chart-5/70 to-chart-2/70" />
      <CardHeader>
        <div className="flex flex-wrap items-center gap-2">
          <StatusBadge status={e.status} />
          <KindBadge kind={e.kind} />
          <SecrecyBadge secrecy={e.secrecy} />
        </div>
        <CardTitle className="pt-1 text-lg leading-snug">{e.title}</CardTitle>
        <CardDescription className="line-clamp-2">{e.description}</CardDescription>
      </CardHeader>
      {hasDetails(e) && <CardContent className="space-y-4">
        <div className="flex flex-wrap gap-x-4 gap-y-1 text-xs text-muted-foreground">
          <span>{tenantById(e.tenantId)?.name}</span>
          <span className="flex items-center gap-1">
            <ListChecks className="size-3.5" />
            {questionCount(e)}
          </span>
        </div>
        <div className="space-y-1.5">
          <div className="flex items-baseline justify-between text-xs">
            <span className="text-muted-foreground">{KIND[e.kind].turnout}</span>
            <span className="tabular font-medium">
              {number(e.votedCount)} / {number(e.eligibleCount)} · {percent(e.votedCount, e.eligibleCount)}
            </span>
          </div>
          <div className="relative">
            <Progress value={turnout * 100} className="h-1.5" />
            <span
              className="absolute -top-0.5 h-2.5 w-0.5 rounded bg-foreground/60"
              style={{ left: `${e.quorumPercent}%` }}
              title={`Quorum ${e.quorumPercent}%`}
            />
          </div>
        </div>
      </CardContent>}
      <CardFooter className="justify-between border-t">
        <span className={cn("text-xs font-medium", isUrgent(e) ? "text-destructive" : "text-muted-foreground")}>
          Closes {relativeTime(e.closesAt)}
        </span>
        <Button asChild>
          <Link to={`/vote/${e.id}`}>
            {KIND[e.kind].invite} <ArrowRight />
          </Link>
        </Button>
      </CardFooter>
    </Card>
  )
}
