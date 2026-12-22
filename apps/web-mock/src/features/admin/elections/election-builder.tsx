import { zodResolver } from "@hookform/resolvers/zod"
import { AlertTriangle, ArrowLeft, Check, CornerDownRight, Lock, Plus, Sparkles, Trash2, UsersRound, X } from "lucide-react"
import { useMemo } from "react"
import { Controller, useFieldArray, useForm, useWatch, type Control, type UseFormRegister } from "react-hook-form"
import { Link, useNavigate, useParams, useSearchParams } from "react-router"
import { toast } from "sonner"
import { z } from "zod"

import { isMock } from "@/api/mode"
import { Markdown } from "@/components/common/markdown"
import { MockBadge } from "@/components/common/mock-badge"
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import { Card, CardContent, CardDescription, CardFooter, CardHeader, CardTitle } from "@/components/ui/card"
import { Checkbox } from "@/components/ui/checkbox"
import { Input } from "@/components/ui/input"
import { Label } from "@/components/ui/label"
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select"
import { Separator } from "@/components/ui/separator"
import { Skeleton } from "@/components/ui/skeleton"
import { Slider } from "@/components/ui/slider"
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs"
import { Textarea } from "@/components/ui/textarea"
import { Tooltip, TooltipContent, TooltipTrigger } from "@/components/ui/tooltip"
import { KIND, KINDS } from "@/features/elections/kind"
import { number } from "@/lib/format"
import { cn } from "@/lib/utils"
import { adminApi } from "@/api/admin"
import { memberCount, planOf, subtree, accountOf } from "@/mocks/admin-api"
import { tenantById, tenantPath } from "@/mocks/api"
import { tenants } from "@/mocks/data"
import type { Election, ElectionKind, Group } from "@/mocks/types"

import { Meter, useAdminContext, useAdminMutation } from "../common"
import { useCollections, useElection, useGroups } from "../queries"

/** Where an election goes that names no collection. */
const DEFAULT_COLLECTION = "General"
const NO_COLLECTION = "none"

const optionSchema = z.object({ id: z.string(), label: z.string().trim().min(1, "Give the option a label") })
const questionSchema = z
  .object({
    id: z.string(),
    title: z.string().trim().min(3, "Write the question").max(500, "At most 500 characters"),
    description: z.string().trim().max(10_000, "At most 10,000 characters").optional(),
    method: z.enum(["single", "multiple", "rating"]),
    options: z.array(optionSchema).min(2, "Add at least two options"),
    optional: z.boolean().optional(),
    maxChoices: z.number().int().min(1).optional(),
    scale: z.number().int().min(3).max(10).optional(),
  })
  .refine((q) => q.method !== "multiple" || (q.maxChoices ?? 0) <= q.options.length, {
    message: "Allow at most as many choices as there are options",
    path: ["maxChoices"],
  })

const schema = z
  .object({
    kind: z.enum(["election", "poll", "survey"]),
    title: z.string().trim().min(3, "At least 3 characters"),
    description: z.string().trim().max(500),
    tenantId: z.string().min(1),
    collectionId: z.string().optional(),
    opensAt: z.string().min(1, "Choose when voting opens"),
    closesAt: z.string().min(1, "Choose when voting closes"),
    secrecy: z.enum(["open", "secret"]),
    resultsVisibility: z.enum(["after_release", "live"]),
    quorumPercent: z.number().min(0).max(100),
    groupIds: z.array(z.string()).min(1, "Send it to at least one group"),
    questions: z.array(questionSchema).min(1, "Add a question"),
  })
  .refine((v) => new Date(v.closesAt) > new Date(v.opensAt), { message: "Voting must close after it opens", path: ["closesAt"] })

/** A manager limited to collections has to name one of them. */
const limitedSchema = schema.refine((v) => v.collectionId, { message: "Choose a collection", path: ["collectionId"] })

type FormValues = z.infer<typeof schema>

const uid = () => Math.random().toString(36).slice(2, 9)
const toLocal = (iso: string) => {
  const d = new Date(iso)
  return new Date(d.getTime() - d.getTimezoneOffset() * 60_000).toISOString().slice(0, 16)
}

/** Voters may skip the questions of a survey unless its manager says otherwise. */
function blankQuestion(kind: ElectionKind = "election"): FormValues["questions"][number] {
  return { id: `q-${uid()}`, title: "", description: "", method: "single", optional: kind === "survey", options: [{ id: `o-${uid()}`, label: "" }, { id: `o-${uid()}`, label: "" }] }
}

function fromElection(e: Election): FormValues {
  return {
    kind: e.kind,
    title: e.title,
    description: e.description,
    tenantId: e.tenantId,
    collectionId: e.collectionId,
    opensAt: toLocal(e.opensAt),
    closesAt: toLocal(e.closesAt),
    secrecy: e.secrecy,
    resultsVisibility: e.resultsVisibility,
    quorumPercent: e.quorumPercent,
    groupIds: e.groupIds,
    questions: e.questions.map((q) => ({ ...q, options: q.options.map((o) => ({ id: o.id, label: o.label })) })),
  }
}

export function ElectionBuilderPage() {
  const { electionId } = useParams()
  const existing = useElection(electionId ?? "")
  if (electionId && existing.isPending) return <Skeleton className="h-[600px] rounded-xl" />
  return <Builder key={electionId ?? "new"} election={electionId ? (existing.data ?? undefined) : undefined} />
}

function Builder({ election }: { election?: Election }) {
  const { org, user, isLimited } = useAdminContext()
  const [params] = useSearchParams()
  const kind = KINDS.find((k) => k === params.get("type")) ?? "election"
  const navigate = useNavigate()
  const collections = useCollections()
  const groups = useGroups()
  const account = accountOf(org.id)
  const orgOptions = tenants.filter((t) => subtree(org.id).includes(t.id))

  const form = useForm<FormValues>({
    resolver: zodResolver(isLimited ? limitedSchema : schema),
    defaultValues: election
      ? fromElection(election)
      : {
          kind,
          title: "",
          description: "",
          tenantId: org.id,
          collectionId: undefined,
          opensAt: toLocal(new Date(Date.now() + 86_400_000).toISOString()),
          closesAt: toLocal(new Date(Date.now() + 8 * 86_400_000).toISOString()),
          ...KIND[kind].defaults,
          groupIds: [],
          questions: [blankQuestion(kind)],
        },
    mode: "onTouched",
  })
  const { register, control, handleSubmit, formState } = form
  const questions = useFieldArray({ control, name: "questions", keyName: "key" })
  const values = useWatch({ control })
  const plan = planOf(values.tenantId ?? org.id)
  const eligible = memberCount(values.groupIds ?? [])
  const overLimit = eligible > plan.votersPerElection
  // Said, not repaired: a secret election must never become open without its manager's doing.
  const secretRefused = values.secrecy === "secret" && !plan.secretBallots

  /** A new draft starts from the defaults of its kind; what the manager has set stays. */
  const chooseKind = (kind: ElectionKind) => {
    form.setValue("kind", kind, { shouldDirty: true })
    if (election) return
    const { secrecy, resultsVisibility, quorumPercent } = KIND[kind].defaults
    const { dirtyFields } = form.formState
    if (!dirtyFields.secrecy) form.setValue("secrecy", secrecy)
    if (!dirtyFields.quorumPercent) form.setValue("quorumPercent", quorumPercent)
    // A secret ballot shows nothing before the release.
    if (!dirtyFields.resultsVisibility) form.setValue("resultsVisibility", form.getValues("secrecy") === "secret" ? "after_release" : resultsVisibility)
    form.getValues("questions").forEach((q, i) => {
      if (!q.title) form.setValue(`questions.${i}.optional`, kind === "survey")
    })
  }

  /** An election goes to groups of its own organization and of those below it (VH-AUD-012). */
  const usable = (tenantId: string) => (groups.data ?? []).filter((g) => subtree(tenantId).includes(g.tenantId))
  const own = user.roles.flatMap((r) => r.collectionIds ?? [])
  const path = tenantPath(values.tenantId ?? org.id).map((t) => t.id)
  const choices = (collections.data ?? []).filter((c) => path.includes(c.tenantId) && (!isLimited || !own.length || own.includes(c.id)))
  const hasDefault = isLimited || choices.some((c) => c.name === DEFAULT_COLLECTION)

  const save = useAdminMutation(
    async ({ v, schedule }: { v: FormValues; schedule: boolean }) => {
      const input = {
        ...v,
        opensAt: new Date(v.opensAt).toISOString(),
        closesAt: new Date(v.closesAt).toISOString(),
        questions: v.questions.map((q) => ({
          ...q,
          maxChoices: q.method === "multiple" ? (q.maxChoices ?? 2) : undefined,
          scale: q.method === "rating" ? (q.scale ?? 5) : undefined,
        })),
      }
      const e = await adminApi.saveElection(user.id, input, election?.id)
      if (!schedule) return { e, schedule }
      try {
        await adminApi.transition(user.id, e.id, "schedule")
        return { e, schedule }
      } catch (refusal) {
        // The draft is saved: go to it, so that another try does not create a second one.
        toast.error(refusal instanceof Error ? refusal.message : "It was not scheduled")
        return { e, schedule: false }
      }
    },
    ({ e, schedule }) => (schedule ? `Scheduled: ${e.title}` : `Draft saved: ${e.title}`),
  )

  const submit = (schedule: boolean) =>
    handleSubmit((v) => save.mutate({ v, schedule }, { onSuccess: ({ e }) => navigate(`/admin/elections/${e.id}`) }))

  const checklist = [
    { ok: (values.title ?? "").trim().length >= 3, label: "Title" },
    { ok: (values.questions ?? []).length > 0 && (values.questions ?? []).every((q) => (q.title ?? "").trim().length >= 3 && (q.options ?? []).filter((o) => o.label?.trim()).length >= 2), label: "Questions and options" },
    { ok: (values.groupIds ?? []).length > 0, label: "Sent to groups" },
    { ok: !overLimit, label: "Within the voter limit" },
    ...(secretRefused ? [{ ok: false, label: "Secret ballots in the plan" }] : []),
    ...(isLimited ? [{ ok: !!values.collectionId, label: "Collection" }] : []),
  ]

  return (
    <form className="space-y-6" onSubmit={(e) => e.preventDefault()} noValidate>
      <div className="space-y-3">
        <Button variant="ghost" size="sm" asChild className="-ml-2 text-muted-foreground">
          <Link to={election ? `/admin/elections/${election.id}` : "/admin/elections"}>
            <ArrowLeft /> {election ? election.title : "Voting"}
          </Link>
        </Button>
        <div className="flex items-center gap-2">
          <h1 className="font-heading text-2xl font-semibold tracking-tight">{election ? "Edit" : "New"} {KIND[values.kind ?? "election"].noun}</h1>
          {isMock("elections") && <MockBadge />}
        </div>
      </div>

      <div className="grid gap-6 xl:grid-cols-[1fr_300px]">
        <div className="min-w-0 space-y-6">
          <Section n={1} title="Details" description="What voters see first.">
            <Field label="Type" hint="Sets the wording and suggests rules; you can change every rule">
              <div className="grid gap-3 sm:grid-cols-3" role="radiogroup" aria-label="Type">
                {KINDS.map((k) => (
                  <ChoiceCard key={k} selected={values.kind === k} onSelect={() => chooseKind(k)} title={KIND[k].label} body={KIND[k].body} />
                ))}
              </div>
            </Field>
            <Field label="Title" error={formState.errors.title?.message} htmlFor="title">
              <Input id="title" placeholder="e.g. Engineering Faculty Council 2027" {...register("title")} />
            </Field>
            <Field label="Description" htmlFor="description" hint="Optional · shown on the ballot's intro">
              <Textarea id="description" rows={3} {...register("description")} />
            </Field>
            <div className="grid gap-4 sm:grid-cols-2">
              <Field label="Organization">
                <Controller
                  control={control}
                  name="tenantId"
                  render={({ field }) => (
                    <Select
                      value={field.value}
                      onValueChange={(id) => {
                        field.onChange(id)
                        // Collections and groups of the other organization are not its to use.
                        form.setValue("collectionId", undefined)
                        form.setValue("groupIds", form.getValues("groupIds").filter((g) => usable(id).some((u) => u.id === g)))
                      }}
                      disabled={!!election && !isMock("elections")}
                    >
                      <SelectTrigger className="w-full">
                        <SelectValue />
                      </SelectTrigger>
                      <SelectContent>
                        {orgOptions.map((t) => (
                          <SelectItem key={t.id} value={t.id}>
                            {t.name}
                          </SelectItem>
                        ))}
                      </SelectContent>
                    </Select>
                  )}
                />
              </Field>
              <Field label="Collection" error={formState.errors.collectionId?.message}>
                <Controller
                  control={control}
                  name="collectionId"
                  render={({ field }) => (
                    <Select
                      value={field.value ?? ""}
                      onValueChange={(id) => field.onChange(id === NO_COLLECTION ? undefined : id)}
                      disabled={!!election && !isMock("elections")}
                    >
                      <SelectTrigger className="w-full" aria-label="Collection" aria-invalid={!!formState.errors.collectionId}>
                        <SelectValue placeholder={isLimited ? "Choose a collection" : DEFAULT_COLLECTION} />
                      </SelectTrigger>
                      <SelectContent>
                        {!hasDefault && <SelectItem value={NO_COLLECTION}>{DEFAULT_COLLECTION}</SelectItem>}
                        {choices.map((c) => (
                          <SelectItem key={c.id} value={c.id}>
                            {c.name}
                          </SelectItem>
                        ))}
                      </SelectContent>
                    </Select>
                  )}
                />
              </Field>
            </div>
          </Section>

          <Section
            n={2}
            title="Questions"
            description="Each question uses a voting method; its editor follows the method's schema."
            footer={
              <Button type="button" variant="outline" onClick={() => questions.append(blankQuestion(values.kind))}>
                <Plus /> Add question
              </Button>
            }
          >
            {questions.fields.map((q, i) => (
              <QuestionEditor
                key={q.key}
                index={i}
                control={control}
                register={register}
                errors={formState.errors.questions?.[i]}
                onRemove={questions.fields.length > 1 ? () => questions.remove(i) : undefined}
              />
            ))}
          </Section>

          <Section n={3} title="Send to groups" description="Members of these groups when voting opens form the eligibility snapshot.">
            <Controller
              control={control}
              name="groupIds"
              render={({ field }) => (
                <GroupPicker groups={usable(values.tenantId ?? org.id)} value={field.value} onChange={field.onChange} />
              )}
            />
            {formState.errors.groupIds && <p className="text-sm text-destructive">{formState.errors.groupIds.message}</p>}
            <div className={cn("flex items-center justify-between rounded-lg border px-4 py-3", overLimit && "border-destructive/50 bg-destructive/5")}>
              <div>
                <p className="text-sm font-medium">
                  <span className="tabular">{number(eligible)}</span> eligible voters
                </p>
                <p className="text-xs text-muted-foreground">Nested groups are counted once</p>
              </div>
              <div className="w-40 space-y-1 text-right">
                <Meter value={eligible} max={plan.votersPerElection} />
                <p className="text-xs text-muted-foreground">
                  {plan.name}: up to {number(plan.votersPerElection)}
                </p>
              </div>
            </div>
            {overLimit && (
              <Alert variant="destructive">
                <AlertTriangle />
                <AlertTitle>Over your plan's voter limit</AlertTitle>
                <AlertDescription>
                  <span>
                    {plan.name} allows {number(plan.votersPerElection)} voters per activity. Choose smaller groups, or{" "}
                    <Link to="/admin/license" className="font-medium underline">
                      upgrade the plan
                    </Link>
                    .
                  </span>
                </AlertDescription>
              </Alert>
            )}
          </Section>

          <Section n={4} title="Window and rules">
            <div className="grid gap-4 sm:grid-cols-2">
              <Field label="Voting opens" htmlFor="opensAt" error={formState.errors.opensAt?.message}>
                <Input id="opensAt" type="datetime-local" {...register("opensAt")} />
              </Field>
              <Field label="Voting closes" htmlFor="closesAt" error={formState.errors.closesAt?.message}>
                <Input id="closesAt" type="datetime-local" {...register("closesAt")} />
              </Field>
            </div>
            <Controller
              control={control}
              name="quorumPercent"
              render={({ field }) => (
                <Field label={field.value ? `Quorum: ${field.value}% turnout` : "No quorum"} hint={eligible && field.value ? `${number(Math.ceil((field.value / 100) * eligible))} of ${number(eligible)} voters` : undefined}>
                  <Slider value={[field.value]} min={0} max={100} step={5} onValueChange={([v]) => field.onChange(v)} aria-label="Quorum percent" />
                </Field>
              )}
            />
            <Separator />
            <Controller
              control={control}
              name="secrecy"
              render={({ field }) => (
                <Field label="Ballot">
                  <div className="grid gap-3 sm:grid-cols-2">
                    <ChoiceCard selected={field.value === "open"} onSelect={() => field.onChange("open")} title="Open ballot" body="Voters can review their own answers; live counts per option." />
                    <ChoiceCard
                      selected={field.value === "secret"}
                      onSelect={() => {
                        field.onChange("secret")
                        form.setValue("resultsVisibility", "after_release")
                      }}
                      locked={!plan.secretBallots}
                      title="Secret ballot"
                      body="Choices stored apart from participation; only turnout is live."
                    />
                  </div>
                </Field>
              )}
            />
            <Controller
              control={control}
              name="resultsVisibility"
              render={({ field }) => (
                <Field label="Results">
                  <div className="grid gap-3 sm:grid-cols-2">
                    <ChoiceCard selected={field.value === "after_release"} onSelect={() => field.onChange("after_release")} title="After release" body="A manager releases them after closing and reconciliation." />
                    <ChoiceCard
                      selected={field.value === "live"}
                      onSelect={() => field.onChange("live")}
                      disabled={values.secrecy === "secret"}
                      title="Live"
                      body={values.secrecy === "secret" ? "Not available for secret ballots." : "Voters see results while voting runs."}
                    />
                  </div>
                </Field>
              )}
            />
          </Section>
        </div>

        <aside className="xl:sticky xl:top-20 xl:self-start">
          <Card>
            <CardHeader>
              <CardTitle className="text-base">Summary</CardTitle>
              <CardDescription>
                {[tenantById(values.tenantId ?? "")?.name, account && account.id !== values.tenantId ? account.name : undefined].filter(Boolean).join(" · ")}
              </CardDescription>
            </CardHeader>
            <CardContent className="space-y-4">
              <ul className="space-y-2">
                {checklist.map((c) => (
                  <li key={c.label} className="flex items-center gap-2 text-sm">
                    <span className={cn("flex size-5 items-center justify-center rounded-full [&>svg]:size-3", c.ok ? "bg-success text-white" : "bg-muted text-muted-foreground")}>
                      {c.ok ? <Check /> : <X />}
                    </span>
                    <span className={c.ok ? "" : "text-muted-foreground"}>{c.label}</span>
                  </li>
                ))}
              </ul>
              <Separator />
              <dl className="grid grid-cols-2 gap-y-2 text-sm">
                <dt className="text-muted-foreground">Type</dt>
                <dd className="text-right">{KIND[values.kind ?? "election"].label}</dd>
                <dt className="text-muted-foreground">Questions</dt>
                <dd className="tabular text-right">{values.questions?.length ?? 0}</dd>
                <dt className="text-muted-foreground">Eligible</dt>
                <dd className="tabular text-right">{number(eligible)}</dd>
                <dt className="text-muted-foreground">Ballot</dt>
                <dd className="text-right capitalize">{values.secrecy}</dd>
                <dt className="text-muted-foreground">Plan</dt>
                <dd className="text-right">{plan.name}</dd>
              </dl>
            </CardContent>
            <CardFooter className="flex-col gap-2 border-t">
              <Button type="button" className="w-full" disabled={save.isPending || overLimit || secretRefused} onClick={submit(true)}>
                Save and schedule
              </Button>
              <Button type="button" variant="outline" className="w-full" disabled={save.isPending || overLimit} onClick={submit(false)}>
                Save draft
              </Button>
            </CardFooter>
          </Card>
        </aside>
      </div>
    </form>
  )
}

function Section({ n, title, description, children, footer }: { n: number; title: string; description?: string; children: React.ReactNode; footer?: React.ReactNode }) {
  return (
    <Card>
      <CardHeader className="flex flex-row items-start gap-3">
        <span className="flex size-7 shrink-0 items-center justify-center rounded-full bg-primary/10 text-sm font-semibold text-primary">{n}</span>
        <div className="space-y-1">
          <CardTitle className="text-base">{title}</CardTitle>
          {description && <CardDescription>{description}</CardDescription>}
        </div>
      </CardHeader>
      <CardContent className="space-y-4">{children}</CardContent>
      {footer && <CardFooter className="border-t">{footer}</CardFooter>}
    </Card>
  )
}

function Field({ label, htmlFor, error, hint, children }: { label: string; htmlFor?: string; error?: string; hint?: string; children: React.ReactNode }) {
  return (
    <div className="grid gap-2">
      <div className="flex items-baseline justify-between gap-2">
        <Label htmlFor={htmlFor}>{label}</Label>
        {hint && <span className="text-xs text-muted-foreground">{hint}</span>}
      </div>
      {children}
      {error && <p className="text-sm text-destructive">{error}</p>}
    </div>
  )
}

function ChoiceCard({ selected, onSelect, title, body, locked, disabled }: { selected: boolean; onSelect: () => void; title: string; body: string; locked?: boolean; disabled?: boolean }) {
  const card = (
    <button
      type="button"
      role="radio"
      aria-checked={selected}
      disabled={locked || disabled}
      onClick={onSelect}
      className={cn(
        "flex w-full flex-col gap-1 rounded-xl border p-4 text-left transition-colors outline-none focus-visible:ring-3 focus-visible:ring-ring/50 disabled:cursor-not-allowed disabled:opacity-60",
        selected ? "border-primary bg-primary/[0.06] ring-1 ring-primary" : "hover:border-primary/40",
      )}
    >
      <span className="flex items-center justify-between text-sm font-medium">
        {title}
        {locked ? (
          <Badge variant="secondary" className="gap-1">
            <Lock className="size-3" /> Town Hall+
          </Badge>
        ) : (
          selected && <Check className="size-4 text-primary" />
        )}
      </span>
      <span className="text-xs text-muted-foreground">{body}</span>
    </button>
  )
  if (!locked) return card
  return (
    <Tooltip>
      <TooltipTrigger asChild>
        <span>{card}</span>
      </TooltipTrigger>
      <TooltipContent className="flex items-center gap-1">
        <Sparkles className="size-3" /> Upgrade to Town Hall or Referendum for secret ballots
      </TooltipContent>
    </Tooltip>
  )
}

function GroupPicker({ groups, value, onChange }: { groups: Group[]; value: string[]; onChange: (v: string[]) => void }) {
  const ordered = useMemo(() => {
    const out: { g: Group; depth: number }[] = []
    const isRoot = (g: Group) => !g.parentId || !groups.some((x) => x.id === g.parentId)
    const walk = (list: Group[], depth: number) =>
      list.forEach((g) => {
        out.push({ g, depth })
        walk(groups.filter((c) => c.parentId === g.id), depth + 1)
      })
    walk(groups.filter(isRoot), 0)
    return out
  }, [groups])

  return (
    <div className="divide-y rounded-lg border">
      {ordered.map(({ g, depth }) => {
        const checked = value.includes(g.id)
        const parentChecked = !!g.parentId && value.includes(g.parentId)
        return (
          <label key={g.id} className="flex cursor-pointer items-center gap-3 px-4 py-2.5 hover:bg-muted/40" style={{ paddingLeft: 16 + depth * 24 }}>
            <Checkbox
              checked={checked || parentChecked}
              disabled={parentChecked}
              onCheckedChange={(c) => onChange(c ? [...value, g.id] : value.filter((id) => id !== g.id))}
            />
            {depth > 0 ? <CornerDownRight className="size-3.5 text-muted-foreground" /> : <UsersRound className="size-4 text-muted-foreground" />}
            <span className="flex-1 text-sm">{g.name}</span>
            <span className="text-xs text-muted-foreground">{tenantById(g.tenantId)?.name}</span>
            <span className="tabular w-16 text-right text-xs font-medium">{number(g.memberCount)}</span>
          </label>
        )
      })}
    </div>
  )
}

/** The longer text of a question, written in Markdown and shown as voters will see it. */
function QuestionText({ index, control, register, error }: { index: number; control: Control<FormValues>; register: UseFormRegister<FormValues>; error?: string }) {
  const name = `questions.${index}.description` as const
  const text = useWatch({ control, name }) ?? ""
  return (
    <Tabs defaultValue="write" className="pl-12">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <p className="text-xs font-medium text-muted-foreground">Details for voters</p>
        <TabsList>
          <TabsTrigger value="write">Write</TabsTrigger>
          <TabsTrigger value="preview">Preview</TabsTrigger>
        </TabsList>
      </div>
      <TabsContent value="write" className="space-y-1">
        <Textarea
          rows={3}
          className="max-h-96 bg-card"
          placeholder="Background, arguments, links…"
          aria-label={`Details of question ${index + 1}`}
          aria-invalid={!!error}
          {...register(name)}
        />
        <p className="text-xs text-muted-foreground">
          Markdown works here: **bold**, *italic*, lists, tables and [links](https://example.org).
        </p>
      </TabsContent>
      <TabsContent value="preview">
        <div className="min-h-16 rounded-lg border bg-card px-3 py-2">
          {text.trim() ? <Markdown>{text}</Markdown> : <p className="text-sm text-muted-foreground">Nothing to preview yet</p>}
        </div>
      </TabsContent>
      {error && <p className="text-sm text-destructive">{error}</p>}
    </Tabs>
  )
}

function QuestionEditor({
  index,
  control,
  register,
  errors,
  onRemove,
}: {
  index: number
  control: Control<FormValues>
  register: UseFormRegister<FormValues>
  errors?: { title?: { message?: string }; description?: { message?: string }; options?: { message?: string; root?: { message?: string } } & Record<number, { label?: { message?: string } } | undefined>; maxChoices?: { message?: string } }
  onRemove?: () => void
}) {
  const options = useFieldArray({ control, name: `questions.${index}.options`, keyName: "key" })
  const method = useWatch({ control, name: `questions.${index}.method` })
  return (
    <div className="space-y-4 rounded-xl border bg-muted/20 p-4">
      <div className="flex flex-wrap items-start gap-3">
        <Badge variant="secondary" className="mt-2 shrink-0">
          Q{index + 1}
        </Badge>
        <div className="min-w-56 flex-1 space-y-1">
          <Input placeholder="Question" aria-label={`Question ${index + 1}`} {...register(`questions.${index}.title`)} className="bg-card" />
          {errors?.title && <p className="text-sm text-destructive">{errors.title.message}</p>}
        </div>
        <Controller
          control={control}
          name={`questions.${index}.method`}
          render={({ field }) => (
            <Select value={field.value} onValueChange={field.onChange}>
              <SelectTrigger className="w-40 bg-card" aria-label="Voting method">
                <SelectValue />
              </SelectTrigger>
              <SelectContent>
                <SelectItem value="single">Single choice</SelectItem>
                <SelectItem value="multiple">Multiple choice</SelectItem>
                <SelectItem value="rating">Rating</SelectItem>
              </SelectContent>
            </Select>
          )}
        />
        {onRemove && (
          <Button type="button" variant="ghost" size="icon" onClick={onRemove} aria-label={`Remove question ${index + 1}`}>
            <Trash2 />
          </Button>
        )}
      </div>

      <QuestionText index={index} control={control} register={register} error={errors?.description?.message} />

      <div className="space-y-2 pl-12">
        <p className="text-xs font-medium text-muted-foreground">{method === "rating" ? "Items to rate" : "Options"}</p>
        {options.fields.map((o, j) => (
          <div key={o.key} className="flex items-center gap-2">
            <span className={cn("size-4 shrink-0 border border-muted-foreground/40", method === "multiple" ? "rounded" : "rounded-full")} />
            <Input placeholder={`Option ${j + 1}`} aria-label={`Option ${j + 1}`} {...register(`questions.${index}.options.${j}.label`)} className="h-8 bg-card" />
            <Button type="button" variant="ghost" size="icon-sm" disabled={options.fields.length <= 2} onClick={() => options.remove(j)} aria-label={`Remove option ${j + 1}`}>
              <X />
            </Button>
          </div>
        ))}
        {(errors?.options?.root?.message ?? errors?.options?.message) && (
          <p className="text-sm text-destructive">{errors?.options?.root?.message ?? errors?.options?.message}</p>
        )}
        {Object.values(errors?.options ?? {}).some((x) => typeof x === "object" && x && "label" in x) && (
          <p className="text-sm text-destructive">Every option needs a label</p>
        )}
        <Button type="button" variant="ghost" size="sm" onClick={() => options.append({ id: `o-${uid()}`, label: "" })}>
          <Plus /> Add option
        </Button>

        <Controller
          control={control}
          name={`questions.${index}.optional`}
          render={({ field }) => (
            <label className="flex w-fit cursor-pointer items-center gap-2 pt-1 text-sm">
              <Checkbox checked={field.value ?? false} onCheckedChange={(on) => field.onChange(on === true)} />
              Voters may skip this question
            </label>
          )}
        />

        {method === "multiple" && (
          <div className="flex items-center gap-2 pt-2">
            <Label className="text-xs text-muted-foreground" htmlFor={`max-${index}`}>
              Voters may choose up to
            </Label>
            <Input id={`max-${index}`} type="number" min={1} defaultValue={2} className="h-8 w-20 bg-card" {...register(`questions.${index}.maxChoices`, { valueAsNumber: true })} />
            {errors?.maxChoices && <p className="text-sm text-destructive">{errors.maxChoices.message}</p>}
          </div>
        )}
        {method === "rating" && (
          <div className="flex items-center gap-2 pt-2">
            <Label className="text-xs text-muted-foreground" htmlFor={`scale-${index}`}>
              Scale from 1 to
            </Label>
            <Input id={`scale-${index}`} type="number" min={3} max={10} defaultValue={5} className="h-8 w-20 bg-card" {...register(`questions.${index}.scale`, { valueAsNumber: true })} />
          </div>
        )}
      </div>
    </div>
  )
}
