import { ArrowRight, CalendarClock, CheckCheck, Inbox, ListChecks, Trophy, Vote } from "lucide-react"
import type { ReactNode } from "react"
import { Link } from "react-router"

import { EmptyState, PageHeader, SectionTitle } from "@/components/common/page-header"
import { Button } from "@/components/ui/button"
import { Card, CardContent, CardDescription, CardFooter, CardHeader, CardTitle } from "@/components/ui/card"
import { Progress } from "@/components/ui/progress"
import { Skeleton } from "@/components/ui/skeleton"
import { LiveIndicator, SecrecyBadge, StatusBadge } from "@/features/elections/election-meta"
import { dateTime, number, percent, relativeTime } from "@/lib/format"
import { useSession } from "@/lib/session"
import { cn } from "@/lib/utils"
import { tenantById } from "@/mocks/api"
import type { Election } from "@/mocks/types"

import { useMyElections, useMyParticipations, useMyResults } from "./queries"

function greeting() {
  const h = new Date().getHours()
  return h < 12 ? "Good morning" : h < 18 ? "Good afternoon" : "Good evening"
}

export function ForYouPage() {
  const { user } = useSession()
  const elections = useMyElections()
  const participations = useMyParticipations()
  const results = useMyResults()

  const voted = new Set(participations.data?.map((p) => p.electionId))
  const open = (elections.data ?? [])
    .filter((e) => e.status === "open" && !voted.has(e.id))
    .sort((a, b) => a.closesAt.localeCompare(b.closesAt))
  const upcoming = (elections.data ?? []).filter((e) => e.status === "scheduled")
  const loading = elections.isPending || participations.isPending

  return (
    <div className="space-y-8">
      <PageHeader
        title={`${greeting()}, ${user.name.split(" ")[0]}`}
        description="Elections sent to your groups, newest deadlines first."
        mock
        actions={<LiveIndicator />}
      />

      <div className="grid grid-cols-3 gap-2 sm:gap-4">
        <Stat icon={<Inbox />} label="Waiting for your vote" value={loading ? undefined : open.length} tone="primary" />
        <Stat icon={<CheckCheck />} label="Votes cast" value={participations.data?.length} />
        <Stat icon={<Trophy />} label="Results released" value={results.data?.length} />
      </div>

      <section className="space-y-3">
        <SectionTitle>Open for you</SectionTitle>
        {loading ? (
          <div className="grid gap-4 md:grid-cols-2">
            <Skeleton className="h-56 rounded-xl" />
            <Skeleton className="h-56 rounded-xl" />
          </div>
        ) : open.length === 0 ? (
          <EmptyState icon={<Vote className="size-5" />} title="You're all caught up">
            When an election is sent to one of your groups, it appears here.
          </EmptyState>
        ) : (
          <div className="grid gap-4 md:grid-cols-2">
            {open.map((e) => (
              <OpenElectionCard key={e.id} election={e} />
            ))}
          </div>
        )}
      </section>

      <div className="grid gap-6 lg:grid-cols-2">
        <section className="space-y-3">
          <SectionTitle>Coming up</SectionTitle>
          <Card className="py-2">
            <CardContent className="divide-y px-0">
              {upcoming.length === 0 && <p className="px-6 py-4 text-sm text-muted-foreground">Nothing scheduled.</p>}
              {upcoming.map((e) => (
                <div key={e.id} className="flex items-center gap-3 px-6 py-3">
                  <span className="flex size-9 items-center justify-center rounded-lg bg-chart-5/12 text-[oklch(0.45_0.12_235)] dark:text-chart-5">
                    <CalendarClock className="size-4" />
                  </span>
                  <div className="min-w-0 flex-1">
                    <p className="truncate text-sm font-medium">{e.title}</p>
                    <p className="text-xs text-muted-foreground">Opens {relativeTime(e.opensAt)} · {dateTime(e.opensAt)}</p>
                  </div>
                  <StatusBadge status={e.status} />
                </div>
              ))}
            </CardContent>
          </Card>
        </section>

        <section className="space-y-3">
          <SectionTitle
            action={
              <Button variant="link" size="sm" asChild className="h-auto p-0">
                <Link to="/me/results">
                  All results <ArrowRight />
                </Link>
              </Button>
            }
          >
            Latest results
          </SectionTitle>
          <Card className="py-2">
            <CardContent className="divide-y px-0">
              {results.data?.map(({ election, result }) => (
                <Link
                  key={election.id}
                  to={`/me/results#${election.id}`}
                  className="flex items-center gap-3 px-6 py-3 transition-colors hover:bg-muted/50"
                >
                  <span className="flex size-9 items-center justify-center rounded-lg bg-primary/10 text-primary">
                    <Trophy className="size-4" />
                  </span>
                  <div className="min-w-0 flex-1">
                    <p className="truncate text-sm font-medium">{election.title}</p>
                    <p className="text-xs text-muted-foreground">
                      Released {relativeTime(result.releasedAt)} · {percent(result.turnout, election.eligibleCount)} turnout
                    </p>
                  </div>
                  <ArrowRight className="size-4 text-muted-foreground" />
                </Link>
              ))}
            </CardContent>
          </Card>
        </section>
      </div>
    </div>
  )
}

function Stat({ icon, label, value, tone }: { icon: ReactNode; label: string; value?: number; tone?: "primary" }) {
  return (
    <Card className="gap-0 py-4">
      <CardContent className="flex items-center gap-4 px-3 sm:px-5">
        <span
          className={cn(
            "hidden size-10 shrink-0 items-center justify-center rounded-xl bg-muted sm:flex text-muted-foreground [&>svg]:size-5",
            tone === "primary" && "bg-primary text-primary-foreground shadow-sm shadow-primary/30",
          )}
        >
          {icon}
        </span>
        <div>
          {value === undefined ? (
            <Skeleton className="mb-1 h-7 w-10" />
          ) : (
            <p className="tabular text-2xl font-semibold tracking-tight">{value}</p>
          )}
          <p className="text-[11px] leading-tight text-muted-foreground sm:text-xs">{label}</p>
        </div>
      </CardContent>
    </Card>
  )
}

function OpenElectionCard({ election: e }: { election: Election }) {
  const org = tenantById(e.tenantId)
  const turnout = e.votedCount / e.eligibleCount
  const hoursLeft = (new Date(e.closesAt).getTime() - Date.now()) / 3_600_000
  const urgent = hoursLeft < 72

  return (
    <Card className="group relative overflow-hidden transition-shadow hover:shadow-md">
      <div className="absolute inset-x-0 top-0 h-1 bg-gradient-to-r from-primary/80 via-chart-5/70 to-chart-2/70" />
      <CardHeader>
        <div className="flex items-center gap-2">
          <StatusBadge status={e.status} />
          <SecrecyBadge secrecy={e.secrecy} />
        </div>
        <CardTitle className="pt-1 text-lg leading-snug">{e.title}</CardTitle>
        <CardDescription className="line-clamp-2">{e.description}</CardDescription>
      </CardHeader>
      <CardContent className="space-y-4">
        <div className="flex flex-wrap gap-x-4 gap-y-1 text-xs text-muted-foreground">
          <span>{org?.name}</span>
          <span className="flex items-center gap-1">
            <ListChecks className="size-3.5" />
            {e.questions.length} {e.questions.length === 1 ? "question" : "questions"}
          </span>
        </div>
        <div className="space-y-1.5">
          <div className="flex items-baseline justify-between text-xs">
            <span className="text-muted-foreground">Turnout</span>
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
      </CardContent>
      <CardFooter className="justify-between border-t">
        <span className={cn("text-xs font-medium", urgent ? "text-destructive" : "text-muted-foreground")}>
          Closes {relativeTime(e.closesAt)}
        </span>
        <Button asChild>
          <Link to={`/vote/${e.id}`}>
            Vote now <ArrowRight />
          </Link>
        </Button>
      </CardFooter>
    </Card>
  )
}
