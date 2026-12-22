import { useMutation, useQueryClient } from "@tanstack/react-query"
import {
  ArrowLeft,
  ArrowRight,
  CalendarClock,
  Check,
  Eye,
  ListChecks,
  Loader2,
  Lock,
  Pencil,
  Send,
  Star,
  Users,
} from "lucide-react"
import { useEffect, useRef, useState } from "react"
import { Link } from "react-router"
import { toast } from "sonner"

import { ballots, isAnswered } from "@/api/ballots"
import { Markdown } from "@/components/common/markdown"
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import { Card, CardContent, CardFooter, CardHeader } from "@/components/ui/card"
import { Progress } from "@/components/ui/progress"
import { KIND } from "@/features/elections/kind"
import { dateTime, relativeTime } from "@/lib/format"
import { useSession } from "@/lib/session"
import { cn } from "@/lib/utils"
import { groupById, tenantById } from "@/api/directory"
import type { Election, Participation, Question } from "@/api/types"

import { QuestionInput, validate, type Answer } from "./question-inputs"
import { ReceiptBox } from "./receipt"

type Step = { kind: "intro" } | { kind: "question"; index: number } | { kind: "review" } | { kind: "done"; participation: Participation }

const METHOD_LABEL = { single: "Choose one", multiple: "Choose several", rating: "Rate each" } as const

export function BallotFlow({ election: e }: { election: Election }) {
  const { user } = useSession()
  const queryClient = useQueryClient()
  const [step, setStep] = useState<Step>({ kind: "intro" })
  const [answers, setAnswers] = useState<Record<string, Answer>>({})
  const [error, setError] = useState<string>()
  const heading = useRef<HTMLHeadingElement>(null)

  // Move focus to the new step's heading so screen readers announce it (VH-SP-007).
  useEffect(() => {
    if (step.kind !== "intro") heading.current?.focus()
  }, [step])

  const cast = useMutation({
    mutationFn: () => ballots.cast(user.id, e, answers),
    onSuccess: (participation) => {
      void queryClient.invalidateQueries({ queryKey: ["me", user.id] })
      // Mark the voting view stale without refetching now, so the confirmation stays on screen.
      void queryClient.invalidateQueries({ queryKey: ["vote", user.id, e.id], refetchType: "none" })
      setStep({ kind: "done", participation })
      toast.success(KIND[e.kind].submitted)
    },
    onError: (err: Error) => {
      toast.error(err.message)
      // The election may have closed or filled up, or the ballot arrived the first time.
      void queryClient.invalidateQueries({ queryKey: ["vote", user.id, e.id] })
    },
  })

  const total = e.questions.length
  const go = (s: Step) => {
    setError(undefined)
    setStep(s)
    window.scrollTo({ top: 0 })
  }

  if (step.kind === "intro") return <Intro election={e} onStart={() => go({ kind: "question", index: 0 })} />
  if (step.kind === "done") return <Confirmation election={e} participation={step.participation} />

  const position = step.kind === "question" ? step.index + 1 : total + 1

  return (
    <div className="space-y-4">
      <div className="space-y-2">
        <div className="flex items-center justify-between text-xs text-muted-foreground">
          <span className="truncate font-medium text-foreground">{e.title}</span>
          <span className="tabular shrink-0">
            {step.kind === "review" ? "Review" : `Question ${position} of ${total}`}
          </span>
        </div>
        <Progress value={(position / (total + 1)) * 100} className="h-1.5" aria-label="Ballot progress" />
      </div>

      {step.kind === "question" ? (
        <QuestionStep
          key={step.index}
          headingRef={heading}
          question={e.questions[step.index]}
          value={answers[e.questions[step.index].id]}
          onChange={(a) => {
            setError(undefined)
            setAnswers((prev) => ({ ...prev, [e.questions[step.index].id]: a }))
          }}
          error={error}
          onBack={() => go(step.index === 0 ? { kind: "intro" } : { kind: "question", index: step.index - 1 })}
          onNext={() => {
            const q = e.questions[step.index]
            const problem = validate(q, answers[q.id])
            if (problem) return setError(problem)
            go(step.index + 1 < total ? { kind: "question", index: step.index + 1 } : { kind: "review" })
          }}
        />
      ) : (
        <Review
          headingRef={heading}
          election={e}
          answers={answers}
          submitting={cast.isPending}
          onEdit={(index) => go({ kind: "question", index })}
          onBack={() => go({ kind: "question", index: total - 1 })}
          onSubmit={() => cast.mutate()}
        />
      )}
    </div>
  )
}

function Intro({ election: e, onStart }: { election: Election; onStart: () => void }) {
  const org = tenantById(e.tenantId)
  const facts = [
    { icon: <ListChecks />, label: "Questions", value: String(e.questions.length) },
    { icon: <CalendarClock />, label: "Closes", value: relativeTime(e.closesAt), hint: dateTime(e.closesAt) },
    e.secrecy === "secret"
      ? { icon: <Lock />, label: "Ballot", value: "Secret", hint: "No one can see your choices" }
      : { icon: <Users />, label: "Ballot", value: "Open", hint: "You can review your answers later" },
    {
      icon: <Eye />,
      label: "Results",
      value: e.resultsVisibility === "live" ? "Live" : "After release",
      hint: e.resultsVisibility === "live" ? "Shown while voting runs" : "Published by the voting manager",
    },
  ]
  return (
    <Card data-ballot="intro" className="overflow-hidden pt-0">
      <div data-slot="ballot-hero" className="h-24 bg-gradient-to-br from-primary via-brand-to to-chart-5 sm:h-28" aria-hidden>
        <svg className="h-full w-full opacity-20" preserveAspectRatio="none" viewBox="0 0 400 100">
          <path d="M0 70 Q100 20 200 60 T400 40 V100 H0Z" fill="white" />
        </svg>
      </div>
      <CardHeader className="gap-2">
        <p className="text-xs font-medium tracking-wide text-muted-foreground uppercase">{KIND[e.kind].label} · {org?.name}</p>
        <h1 data-slot="ballot-title" className="font-heading text-2xl font-semibold tracking-tight text-balance">{e.title}</h1>
        <p className="text-sm text-muted-foreground">{e.description}</p>
      </CardHeader>
      <CardContent className="space-y-5">
        <dl data-slot="facts" className="grid grid-cols-2 gap-3">
          {facts.map((f) => (
            <div key={f.label} className="rounded-xl border bg-muted/30 p-3">
              <dt className="flex items-center gap-1.5 text-xs text-muted-foreground [&>svg]:size-3.5">
                {f.icon}
                {f.label}
              </dt>
              <dd className="mt-1 text-sm font-semibold">{f.value}</dd>
              {f.hint && <dd className="text-xs text-muted-foreground">{f.hint}</dd>}
            </div>
          ))}
        </dl>
        <p className="text-xs text-muted-foreground">
          {e.groupIds.length > 0 && `Sent to ${e.groupIds.map((g) => groupById(g)?.name).join(", ")}. `}You can take part once; your {KIND[e.kind].paper} cannot be
          changed after you submit.
        </p>
      </CardContent>
      <CardFooter>
        <Button size="lg" className="w-full sm:ml-auto sm:w-auto" onClick={onStart} autoFocus>
          {KIND[e.kind].start} <ArrowRight />
        </Button>
      </CardFooter>
    </Card>
  )
}

function QuestionStep({
  headingRef,
  question: q,
  value,
  onChange,
  error,
  onBack,
  onNext,
}: {
  headingRef: React.RefObject<HTMLHeadingElement | null>
  question: Question
  value: Answer | undefined
  onChange: (a: Answer) => void
  error?: string
  onBack: () => void
  onNext: () => void
}) {
  return (
    <Card className="animate-in fade-in-0 slide-in-from-right-4 duration-300">
      <CardHeader className="gap-2">
        <div className="flex gap-2">
          <Badge variant="secondary">
            {METHOD_LABEL[q.method]}
            {q.method === "multiple" && q.maxChoices ? ` · up to ${q.maxChoices}` : ""}
            {q.method === "rating" ? ` · 1–${q.scale ?? 5}` : ""}
          </Badge>
          {q.optional && <Badge variant="outline">Optional</Badge>}
        </div>
        <h1 ref={headingRef} tabIndex={-1} data-slot="ballot-title" className="font-heading text-xl font-semibold tracking-tight outline-none">
          {q.title}
        </h1>
        {q.description && <Markdown>{q.description}</Markdown>}
      </CardHeader>
      <CardContent className="space-y-3">
        <QuestionInput question={q} value={value} onChange={onChange} />
        {error && (
          <p role="alert" className="text-sm font-medium text-destructive">
            {error}
          </p>
        )}
      </CardContent>
      <CardFooter className="justify-between gap-2 border-t">
        <Button variant="ghost" onClick={onBack}>
          <ArrowLeft /> Back
        </Button>
        <div className="flex gap-2">
          {q.optional && isAnswered(value) && (
            <Button variant="ghost" onClick={() => onChange([])}>
              Clear answer
            </Button>
          )}
          <Button onClick={onNext}>
            {q.optional && !isAnswered(value) ? "Skip" : "Next"} <ArrowRight />
          </Button>
        </div>
      </CardFooter>
    </Card>
  )
}

function Review({
  headingRef,
  election: e,
  answers,
  submitting,
  onEdit,
  onBack,
  onSubmit,
}: {
  headingRef: React.RefObject<HTMLHeadingElement | null>
  election: Election
  answers: Record<string, Answer>
  submitting: boolean
  onEdit: (index: number) => void
  onBack: () => void
  onSubmit: () => void
}) {
  return (
    <Card className="animate-in fade-in-0 slide-in-from-right-4 duration-300">
      <CardHeader className="gap-1">
        <h1 ref={headingRef} tabIndex={-1} data-slot="ballot-title" className="font-heading text-xl font-semibold tracking-tight outline-none">
          {KIND[e.kind].review}
        </h1>
        <p className="text-sm text-muted-foreground">Check your answers. Once submitted, your {KIND[e.kind].paper} cannot be changed.</p>
      </CardHeader>
      <CardContent className="space-y-3">
        {e.questions.map((q, i) => (
          <div key={q.id} className="rounded-xl border p-4">
            <div className="flex items-start justify-between gap-3">
              <div className="space-y-0.5">
                <p className="text-xs text-muted-foreground">Question {i + 1}</p>
                <p className="text-sm font-medium">{q.title}</p>
              </div>
              <Button variant="ghost" size="sm" onClick={() => onEdit(i)} aria-label={`Change answer to question ${i + 1}`}>
                <Pencil /> Change
              </Button>
            </div>
            <AnswerSummary question={q} answer={answers[q.id]} />
          </div>
        ))}
        {e.secrecy === "secret" && (
          <Alert>
            <Lock />
            <AlertTitle>Secret ballot</AlertTitle>
            <AlertDescription>
              Your choices are stored separately from the record that you voted. You will get a receipt, not a copy of your
              answers.
            </AlertDescription>
          </Alert>
        )}
      </CardContent>
      <CardFooter className="justify-between gap-2 border-t">
        <Button variant="ghost" onClick={onBack} disabled={submitting}>
          <ArrowLeft /> Back
        </Button>
        <Button size="lg" onClick={onSubmit} disabled={submitting}>
          {submitting ? <Loader2 className="animate-spin" /> : <Send />}
          {submitting ? "Submitting…" : KIND[e.kind].submit}
        </Button>
      </CardFooter>
    </Card>
  )
}

function AnswerSummary({ question: q, answer }: { question: Question; answer?: Answer }) {
  if (!isAnswered(answer)) return <p className="mt-3 text-sm text-muted-foreground">Not answered</p>
  if (Array.isArray(answer)) {
    return (
      <ul className="mt-3 flex flex-wrap gap-1.5">
        {answer.map((id) => (
          <li key={id} className="flex items-center gap-1 rounded-md bg-primary/10 px-2 py-1 text-xs font-medium text-primary">
            <Check className="size-3" />
            {q.options.find((o) => o.id === id)?.label}
          </li>
        ))}
      </ul>
    )
  }
  return (
    <ul className="mt-3 space-y-1.5">
      {q.options.map((o) => (
        <li key={o.id} className="flex items-center justify-between text-sm">
          <span className="text-muted-foreground">{o.label}</span>
          <span className="flex gap-0.5" aria-label={`${answer[o.id]} of ${q.scale ?? 5}`}>
            {Array.from({ length: q.scale ?? 5 }, (_, i) => (
              <Star
                key={i}
                className={cn("size-3.5", i < (answer[o.id] ?? 0) ? "fill-chart-3 text-chart-3" : "text-muted-foreground/30")}
              />
            ))}
          </span>
        </li>
      ))}
    </ul>
  )
}

function Confirmation({ election: e, participation: p }: { election: Election; participation: Participation }) {
  const heading = useRef<HTMLHeadingElement>(null)
  useEffect(() => heading.current?.focus(), [])
  return (
    <Card className="animate-in fade-in-0 zoom-in-95 py-10 duration-500">
      <CardContent className="flex flex-col items-center gap-5 text-center">
        <span className="relative flex size-16 items-center justify-center">
          <span className="absolute inset-0 animate-ping rounded-full bg-success/25 [animation-iteration-count:2]" />
          <span className="relative flex size-16 items-center justify-center rounded-full bg-success text-success-foreground shadow-lg shadow-success/30">
            <Check className="size-8" strokeWidth={3} />
          </span>
        </span>
        <div className="space-y-1.5">
          <h1 ref={heading} tabIndex={-1} data-slot="ballot-title" className="font-heading text-2xl font-semibold tracking-tight outline-none">
            {KIND[e.kind].thanks}
          </h1>
          <p className="text-sm text-muted-foreground">
            {KIND[e.kind].submitted}: <span className="font-medium text-foreground">{e.title}</span>, {dateTime(p.votedAt)}.
          </p>
        </div>
        <div className="w-full max-w-sm">
          <ReceiptBox receipt={p.receipt} />
        </div>
        <p className="max-w-sm text-xs text-muted-foreground">
          {e.secrecy === "secret"
            ? "Keep this receipt: it proves you took part. Your choices are not linked to it."
            : "You can see your answers any time in My votes."}{" "}
          {e.resultsVisibility === "live"
            ? "Results are visible while voting runs."
            : `Results appear in My VoteHub once released, after voting closes ${relativeTime(e.closesAt)}.`}
        </p>
        <div className="flex flex-wrap justify-center gap-2">
          <Button asChild>
            <Link to="/me">Back to My VoteHub</Link>
          </Button>
          <Button variant="outline" asChild>
            <Link to="/me/votes">My votes</Link>
          </Button>
          {e.resultsVisibility === "live" && (
            <Button variant="outline" asChild>
              <Link to="/me/results">Live results</Link>
            </Button>
          )}
        </div>
      </CardContent>
    </Card>
  )
}
