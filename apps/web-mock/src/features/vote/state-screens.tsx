import { ArrowLeft, Ban, CalendarClock, CheckCircle2, Clock, Gauge, LogIn, SearchX, Trophy } from "lucide-react"
import { useEffect, useState, type ReactNode } from "react"
import { Link } from "react-router"

import { Button } from "@/components/ui/button"
import { Card, CardContent } from "@/components/ui/card"
import { ResultCard } from "@/features/me/results"
import { dateTime, relativeTime } from "@/lib/format"
import { cn } from "@/lib/utils"
import type { VotingView } from "@/mocks/types"

import { ReceiptBox } from "./receipt"

const TONES = {
  neutral: "bg-muted text-muted-foreground",
  info: "bg-chart-5/12 text-info-strong",
  success: "bg-success/12 text-success-strong",
  warning: "bg-warning/15 text-warning-strong",
  danger: "bg-destructive/10 text-destructive",
}

export function StateScreen({
  icon,
  tone = "neutral",
  eyebrow,
  title,
  children,
  actions,
}: {
  icon: ReactNode
  tone?: keyof typeof TONES
  eyebrow?: string
  title: string
  children?: ReactNode
  actions?: ReactNode
}) {
  return (
    <Card className="py-10">
      <CardContent className="flex flex-col items-center gap-4 text-center">
        <span className={cn("flex size-14 items-center justify-center rounded-2xl [&>svg]:size-7", TONES[tone])}>{icon}</span>
        <div className="space-y-1.5">
          {eyebrow && <p className="text-xs font-medium tracking-wide text-muted-foreground uppercase">{eyebrow}</p>}
          <h1 data-slot="ballot-title" className="font-heading text-xl font-semibold tracking-tight text-balance">{title}</h1>
        </div>
        {children && <div className="max-w-md space-y-4 text-sm text-muted-foreground">{children}</div>}
        <div className="flex flex-wrap justify-center gap-2 pt-2">
          {actions ?? (
            <Button variant="outline" asChild>
              <Link to="/me">
                <ArrowLeft /> Back to My VoteHub
              </Link>
            </Button>
          )}
        </div>
      </CardContent>
    </Card>
  )
}

/** Every state of VH-SP-005 except "ready", which is the ballot itself. */
export function VotingStateScreen({ view }: { view: VotingView }) {
  const e = view.election
  switch (view.state) {
    case "not_found":
      return (
        <StateScreen icon={<SearchX />} title="Election not found">
          This election does not exist or is not available to your organization.
        </StateScreen>
      )
    case "not_eligible":
      return (
        <StateScreen icon={<Ban />} tone="danger" eyebrow={e?.title} title="You are not eligible to vote">
          <p>This election was sent to groups you are not a member of. If you think this is a mistake, contact your election manager.</p>
        </StateScreen>
      )
    case "already_voted":
      return (
        <StateScreen icon={<CheckCircle2 />} tone="success" eyebrow={e?.title} title="You have already voted">
          <p>Each voter casts one ballot. Yours was recorded on {view.participation && dateTime(view.participation.votedAt)}.</p>
          {view.participation && <ReceiptBox receipt={view.participation.receipt} />}
        </StateScreen>
      )
    case "not_yet_open":
      return (
        <StateScreen icon={<CalendarClock />} tone="info" eyebrow={e?.title} title="Voting opens soon">
          {e && (
            <>
              <Countdown to={e.opensAt} />
              <p>Opens {dateTime(e.opensAt)}. We'll let you know when it starts.</p>
            </>
          )}
        </StateScreen>
      )
    case "closed":
      return (
        <StateScreen icon={<Clock />} tone="warning" eyebrow={e?.title} title="Voting has closed">
          <p>
            Voting ended {e && relativeTime(e.closesAt)}. The totals are being reconciled; results appear in My VoteHub once
            they are released.
          </p>
        </StateScreen>
      )
    case "not_built":
      return (
        <StateScreen icon={<CalendarClock />} tone="info" eyebrow={e?.title} title="Voting is not available yet">
          <p>You are eligible and the election is open, but this version of VoteHub cannot take ballots: the Ballot Box is not built yet.</p>
        </StateScreen>
      )
    case "voter_limit":
      return (
        <StateScreen icon={<Gauge />} tone="warning" eyebrow={e?.title} title="This election is full">
          <p>
            It reached its limit of {e?.voterLimit} voters, so no more ballots can be accepted. Your organization's admin can
            raise the limit or upgrade the plan.
          </p>
        </StateScreen>
      )
    case "released":
      return e && view.result ? (
        <div className="space-y-4">
          <div className="flex items-center gap-3">
            <span className="flex size-10 items-center justify-center rounded-xl bg-primary/10 text-primary">
              <Trophy className="size-5" />
            </span>
            <div>
              <p className="text-xs font-medium tracking-wide text-muted-foreground uppercase">Results released</p>
              <p className="text-sm text-muted-foreground">
                {view.participation ? "You voted in this election." : "You did not vote in this election."}
              </p>
            </div>
          </div>
          <ResultCard election={e} result={view.result} />
        </div>
      ) : (
        <StateScreen icon={<Trophy />} title="Results released" />
      )
    case "ready":
      return null
  }
}

export function SignInRequired({ returnTo }: { returnTo: string }) {
  return (
    <StateScreen
      icon={<LogIn />}
      tone="info"
      title="Sign in to vote"
      actions={
        <Button asChild>
          <Link to={returnTo}>
            <LogIn /> Sign in
          </Link>
        </Button>
      }
    >
      <p>Only registered voters of the organization can open this ballot. You'll come straight back here after signing in.</p>
    </StateScreen>
  )
}

function Countdown({ to }: { to: string }) {
  const [now, setNow] = useState(() => Date.now())
  useEffect(() => {
    const id = setInterval(() => setNow(Date.now()), 1000)
    return () => clearInterval(id)
  }, [])
  const left = Math.max(0, new Date(to).getTime() - now)
  const parts = [
    { label: "days", value: Math.floor(left / 86_400_000) },
    { label: "hours", value: Math.floor(left / 3_600_000) % 24 },
    { label: "min", value: Math.floor(left / 60_000) % 60 },
    { label: "sec", value: Math.floor(left / 1000) % 60 },
  ]
  return (
    <div className="flex justify-center gap-2" role="timer" aria-label={`Opens ${relativeTime(to)}`}>
      {parts.map((p) => (
        <div key={p.label} className="w-16 rounded-xl border bg-background py-2">
          <p className="tabular text-2xl font-semibold text-foreground">{String(p.value).padStart(2, "0")}</p>
          <p className="text-[11px] text-muted-foreground">{p.label}</p>
        </div>
      ))}
    </div>
  )
}
