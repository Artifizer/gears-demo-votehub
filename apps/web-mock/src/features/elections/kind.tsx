import { ClipboardList, Vote, Zap } from "lucide-react"
import type { ReactNode } from "react"

import { Badge } from "@/components/ui/badge"
import type { Election, ElectionKind } from "@/mocks/types"

type Rules = Pick<Election, "secrecy" | "resultsVisibility" | "quorumPercent">

/** What a kind changes: words, and where the builder starts. No rule follows it (ADR-0019). */
interface Kind {
  label: string
  plural: string
  /** Inside a sentence. */
  noun: string
  icon: ReactNode
  body: string
  /** Suggested to a new draft; the manager may change each. */
  defaults: Rules
  /** The link to a waiting ballot. */
  invite: string
  start: string
  submit: string
  submitted: string
  review: string
  thanks: string
  /** The share of the people asked who answered. */
  turnout: string
  /** What the voter hands in. */
  paper: string
}

const VOTING = {
  invite: "Vote now",
  start: "Start voting",
  submit: "Submit ballot",
  submitted: "Your ballot was recorded",
  review: "Review your ballot",
  thanks: "Thank you for voting",
  paper: "ballot",
  turnout: "Turnout",
}

export const KIND: Record<ElectionKind, Kind> = {
  election: {
    ...VOTING,
    label: "Election",
    plural: "Elections",
    noun: "election",
    icon: <Vote />,
    body: "A formal decision, with a quorum and results released by a manager.",
    defaults: { secrecy: "open", resultsVisibility: "after_release", quorumPercent: 25 },
  },
  poll: {
    ...VOTING,
    label: "Poll",
    plural: "Polls",
    noun: "poll",
    icon: <Zap />,
    body: "A quick question. No quorum, live results.",
    defaults: { secrecy: "open", resultsVisibility: "live", quorumPercent: 0 },
  },
  survey: {
    label: "Survey",
    plural: "Surveys",
    noun: "survey",
    icon: <ClipboardList />,
    body: "Feedback on several questions. No quorum, questions may be skipped.",
    defaults: { secrecy: "open", resultsVisibility: "after_release", quorumPercent: 0 },
    invite: "Take part",
    start: "Start survey",
    submit: "Submit answers",
    submitted: "Your answers were recorded",
    review: "Review your answers",
    thanks: "Thank you for taking part",
    paper: "answers",
    turnout: "Response rate",
  },
}

export const KINDS = Object.keys(KIND) as ElectionKind[]

export function KindBadge({ kind }: { kind: ElectionKind }) {
  return (
    <Badge variant="outline" className="gap-1 text-muted-foreground [&>svg]:size-3">
      {KIND[kind].icon}
      {KIND[kind].label}
    </Badge>
  )
}
