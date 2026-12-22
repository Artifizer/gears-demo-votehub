import { ArrowRight, Pencil, ShieldAlert } from "lucide-react"
import { useState, type ReactNode } from "react"

import { Alert, AlertDescription } from "@/components/ui/alert"
import { Button } from "@/components/ui/button"
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
  DialogTrigger,
} from "@/components/ui/dialog"
import { Input } from "@/components/ui/input"
import { Label } from "@/components/ui/label"
import { RadioGroup, RadioGroupItem } from "@/components/ui/radio-group"
import { Switch } from "@/components/ui/switch"
import { Textarea } from "@/components/ui/textarea"
import { number } from "@/lib/format"
import { cn } from "@/lib/utils"
import { plans } from "@/mocks/admin-data"
import { productApi } from "@/api/product"
import { REASON_LENGTH, type Row } from "@/mocks/product-api"
import type { PlanId } from "@/mocks/types"

import { useProductMutation } from "./queries"
import type { FieldDef, ResourceDef } from "./registry"

function ReasonField({ value, onChange }: { value: string; onChange: (v: string) => void }) {
  const short = value.length > 0 && value.trim().length < REASON_LENGTH
  return (
    <div className="space-y-1.5">
      <Label htmlFor="reason">Reason</Label>
      <Textarea
        id="reason"
        rows={2}
        placeholder="e.g. Support ticket #4512: the customer asked for the change"
        value={value}
        aria-invalid={short || undefined}
        onChange={(e) => onChange(e.target.value)}
      />
      <p className={cn("text-xs", short ? "text-destructive" : "text-muted-foreground")}>
        Required, at least {REASON_LENGTH} characters. Stored in the product audit with your name and every changed field.
      </p>
    </div>
  )
}

function Diff({ changes }: { changes: { label: string; from: ReactNode; to: ReactNode }[] }) {
  if (changes.length === 0) return <p className="text-sm text-muted-foreground">No changes yet.</p>
  return (
    <ul className="space-y-1.5 rounded-lg border bg-muted/30 p-3 text-sm">
      {changes.map((c) => (
        <li key={c.label} className="grid grid-cols-[7rem_1fr] items-baseline gap-2">
          <span className="text-muted-foreground">{c.label}</span>
          <span className="flex min-w-0 flex-wrap items-center gap-1.5">
            <span className="truncate text-muted-foreground line-through">{c.from || "—"}</span>
            <ArrowRight className="size-3.5 shrink-0 text-muted-foreground" />
            <span className="truncate font-medium">{c.to || "—"}</span>
          </span>
        </li>
      ))}
    </ul>
  )
}

const said = (field: FieldDef, value: string) => (field.type === "bool" ? (value === "true" ? "Yes" : "No") : value)

/** Edit the fields a gear marks editable (VH-SA-005). Secrets and choices are never editable. */
export function EditMetadataDialog({ def, row }: { def: ResourceDef; row: Row }) {
  const editable = def.fields.filter((f) => f.editable)
  const initial = () => Object.fromEntries(editable.map((f) => [f.key, String(row[f.key] ?? "")]))
  const [open, setOpen] = useState(false)
  const [values, setValues] = useState<Record<string, string>>(initial)
  const [reason, setReason] = useState("")
  const save = useProductMutation(
    (actor, a: { patch: Record<string, unknown>; reason: string }) => productApi.update(actor, def.key, row, a.patch, a.reason),
    `${def.label} updated and audited`,
  )

  const changed = editable.filter((f) => values[f.key] !== String(row[f.key] ?? ""))
  const invalidEmail = editable.some((f) => f.type === "email" && values[f.key] && !/^\S+@\S+\.\S+$/.test(values[f.key]))
  const emptyRequired = editable.some((f) => f.type === "text" && !values[f.key]?.trim())

  return (
    <Dialog
      open={open}
      onOpenChange={(o) => {
        setOpen(o)
        if (o) {
          setValues(initial())
          setReason("")
        }
      }}
    >
      <DialogTrigger asChild>
        <Button variant="outline">
          <Pencil />
          Edit metadata
        </Button>
      </DialogTrigger>
      <DialogContent className="sm:max-w-lg">
        <DialogHeader>
          <DialogTitle>Edit {def.label.toLowerCase()} metadata</DialogTitle>
          <DialogDescription>
            Only fields that {def.gear} marks editable appear here. The change goes through the gear's own API.
          </DialogDescription>
        </DialogHeader>
        <form
          className="space-y-4"
          onSubmit={(e) => {
            e.preventDefault()
            const patch = Object.fromEntries(changed.map((f) => [f.key, f.type === "bool" ? values[f.key] === "true" : values[f.key]]))
            save.mutate({ patch, reason }, { onSuccess: () => setOpen(false) })
          }}
        >
          {editable.map((f) => (
            <div key={f.key} className="space-y-1.5">
              <Label htmlFor={`f-${f.key}`}>{f.label}</Label>
              {f.type === "longtext" ? (
                <Textarea
                  id={`f-${f.key}`}
                  rows={3}
                  value={values[f.key]}
                  onChange={(e) => setValues((v) => ({ ...v, [f.key]: e.target.value }))}
                />
              ) : f.type === "bool" ? (
                <Switch
                  id={`f-${f.key}`}
                  className="block"
                  checked={values[f.key] === "true"}
                  onCheckedChange={(on) => setValues((v) => ({ ...v, [f.key]: String(on) }))}
                />
              ) : (
                <Input
                  id={`f-${f.key}`}
                  type={f.type === "email" ? "email" : "text"}
                  value={values[f.key]}
                  onChange={(e) => setValues((v) => ({ ...v, [f.key]: e.target.value }))}
                />
              )}
              {f.help && <p className="text-xs text-muted-foreground">{f.help}</p>}
            </div>
          ))}
          <div className="space-y-1.5">
            <Label>Changes</Label>
            <Diff changes={changed.map((f) => ({ label: f.label, from: said(f, String(row[f.key] ?? "")), to: said(f, values[f.key]) }))} />
          </div>
          <ReasonField value={reason} onChange={setReason} />
          <DialogFooter>
            <Button type="button" variant="outline" onClick={() => setOpen(false)}>
              Cancel
            </Button>
            <Button
              type="submit"
              disabled={changed.length === 0 || reason.trim().length < REASON_LENGTH || invalidEmail || emptyRequired || save.isPending}
            >
              {save.isPending ? "Saving…" : "Save and audit"}
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  )
}

/** Change an account's plan and per-account limit overrides (VH-SA-006). */
export function ChangePlanDialog({ row, trigger }: { row: Row; trigger?: ReactNode }) {
  const [open, setOpen] = useState(false)
  const [planId, setPlanId] = useState<PlanId>(row.plan as PlanId)
  const [voters, setVoters] = useState(String(row.votersPerElection))
  const [active, setActive] = useState(String(row.activeElections))
  const [reason, setReason] = useState("")
  const save = useProductMutation(
    (actor, a: { planId: PlanId; voters: number; active: number; reason: string }) =>
      productApi.changePlan(actor, row, a.planId, { votersPerElection: a.voters, activeElections: a.active }, a.reason),
    "Licence updated and audited",
  )
  const plan = plans.find((p) => p.id === planId) ?? plans[0]
  const from = plans.find((p) => p.id === row.plan)
  const v = Number(voters)
  const a = Number(active)
  const valid = Number.isInteger(v) && v > 0 && Number.isInteger(a) && a > 0
  const changes = [
    ...(planId !== row.plan ? [{ label: "Plan", from: from?.name, to: plan.name }] : []),
    ...(v !== row.votersPerElection ? [{ label: "Voters", from: number(Number(row.votersPerElection)), to: number(v) }] : []),
    ...(a !== row.activeElections ? [{ label: "Active", from: String(row.activeElections), to: String(a) }] : []),
  ]
  const downgrade = from && plan.price < from.price

  return (
    <Dialog
      open={open}
      onOpenChange={(o) => {
        setOpen(o)
        if (o) {
          setPlanId(row.plan as PlanId)
          setVoters(String(row.votersPerElection))
          setActive(String(row.activeElections))
          setReason("")
        }
      }}
    >
      <DialogTrigger asChild>{trigger ?? <Button>Change plan</Button>}</DialogTrigger>
      <DialogContent className="sm:max-w-xl">
        <DialogHeader>
          <DialogTitle>Change plan of {String(row.account)}</DialogTitle>
          <DialogDescription>Applies to the account and all its faculties. Limits above the plan's are overrides.</DialogDescription>
        </DialogHeader>
        <form
          className="space-y-4"
          onSubmit={(e) => {
            e.preventDefault()
            save.mutate({ planId, voters: v, active: a, reason }, { onSuccess: () => setOpen(false) })
          }}
        >
          <RadioGroup
            aria-label="Plan"
            value={planId}
            onValueChange={(id) => {
              const p = plans.find((x) => x.id === id)
              if (!p) return
              setPlanId(p.id)
              setVoters(String(p.votersPerElection))
              setActive(String(p.activeElections))
            }}
            className="grid gap-2 sm:grid-cols-3"
          >
            {plans.map((p) => (
              <Label
                key={p.id}
                htmlFor={`plan-${p.id}`}
                className="flex cursor-pointer flex-col items-start gap-1 rounded-lg border p-3 font-normal has-[[data-state=checked]]:border-primary has-[[data-state=checked]]:bg-primary/5"
              >
                <span className="flex w-full items-center justify-between">
                  <span className="font-medium">{p.name}</span>
                  <RadioGroupItem id={`plan-${p.id}`} value={p.id} />
                </span>
                <span className="text-xs text-muted-foreground">
                  ${p.price}/mo · {number(p.votersPerElection)} voters · {p.activeElections} active
                </span>
              </Label>
            ))}
          </RadioGroup>
          <div className="grid gap-3 sm:grid-cols-2">
            <div className="space-y-1.5">
              <Label htmlFor="ov-voters">Voters per election</Label>
              <Input id="ov-voters" inputMode="numeric" value={voters} onChange={(e) => setVoters(e.target.value)} />
              {v !== plan.votersPerElection && valid && <p className="text-xs text-primary">Override (plan: {number(plan.votersPerElection)})</p>}
            </div>
            <div className="space-y-1.5">
              <Label htmlFor="ov-active">Active elections</Label>
              <Input id="ov-active" inputMode="numeric" value={active} onChange={(e) => setActive(e.target.value)} />
              {a !== plan.activeElections && valid && <p className="text-xs text-primary">Override (plan: {plan.activeElections})</p>}
            </div>
          </div>
          {downgrade && (
            <Alert>
              <ShieldAlert />
              <AlertDescription>
                Downgrades apply to new elections. Running elections keep the limits they were opened with.
              </AlertDescription>
            </Alert>
          )}
          <Diff changes={changes} />
          <ReasonField value={reason} onChange={setReason} />
          <DialogFooter>
            <Button type="button" variant="outline" onClick={() => setOpen(false)}>
              Cancel
            </Button>
            <Button type="submit" disabled={!valid || changes.length === 0 || reason.trim().length < REASON_LENGTH || save.isPending}>
              {save.isPending ? "Saving…" : "Save and audit"}
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  )
}
