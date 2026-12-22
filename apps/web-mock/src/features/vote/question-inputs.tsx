// Method-specific inputs (VH-SP-002). In the product they are driven by each voting
// method's form schema; the mock hard-codes the three MVP methods.

import { Star } from "lucide-react"
import { RadioGroup as RadioGroupPrimitive } from "radix-ui"
import { useState } from "react"

import { Checkbox } from "@/components/ui/checkbox"
import { RadioGroup, RadioGroupItem } from "@/components/ui/radio-group"
import { isAnswered } from "@/api/ballots"
import { cn } from "@/lib/utils"
import type { Question } from "@/mocks/types"

export type Answer = string[] | Record<string, number>

const optionCard =
  "flex cursor-pointer items-start gap-3 rounded-xl border bg-card p-4 transition-colors hover:border-primary/40 hover:bg-primary/[0.03] has-[[data-state=checked]]:border-primary has-[[data-state=checked]]:bg-primary/[0.06] has-[[data-state=checked]]:ring-1 has-[[data-state=checked]]:ring-primary has-[:disabled]:cursor-not-allowed has-[:disabled]:opacity-50"

export function QuestionInput({
  question: q,
  value,
  onChange,
}: {
  question: Question
  value: Answer | undefined
  onChange: (a: Answer) => void
}) {
  switch (q.method) {
    case "single": {
      const selected = Array.isArray(value) ? value[0] : undefined
      return (
        <RadioGroup value={selected ?? ""} onValueChange={(v) => onChange([v])} aria-label={q.title} className="gap-3" data-slot="options">
          {q.options.map((o) => (
            <label key={o.id} data-slot="option" className={optionCard}>
              <RadioGroupItem value={o.id} className="mt-0.5" />
              <OptionText label={o.label} description={o.description} />
            </label>
          ))}
        </RadioGroup>
      )
    }
    case "multiple": {
      const selected = Array.isArray(value) ? value : []
      const max = q.maxChoices ?? q.options.length
      return (
        <fieldset>
          <legend className="sr-only">{q.title}</legend>
          <p className="mb-3 text-xs text-muted-foreground" aria-live="polite">
            {selected.length} of {max} selected
          </p>
          <div data-slot="options" className="space-y-3">
          {q.options.map((o) => {
            const checked = selected.includes(o.id)
            return (
              <label key={o.id} data-slot="option" className={optionCard}>
                <Checkbox
                  className="mt-0.5"
                  checked={checked}
                  disabled={!checked && selected.length >= max}
                  onCheckedChange={(c) =>
                    onChange(c ? [...selected, o.id] : selected.filter((id) => id !== o.id))
                  }
                />
                <OptionText label={o.label} description={o.description} />
              </label>
            )
          })}
          </div>
        </fieldset>
      )
    }
    case "rating": {
      const ratings = value && !Array.isArray(value) ? value : {}
      return (
        <div data-slot="options" className="space-y-3">
          {q.options.map((o) => (
            <div key={o.id} data-slot="option" className="flex flex-col gap-3 rounded-xl border bg-card p-4 sm:flex-row sm:items-center sm:justify-between">
              <OptionText label={o.label} description={o.description} />
              <StarRating
                label={o.label}
                max={q.scale ?? 5}
                value={ratings[o.id]}
                onChange={(n) => onChange({ ...ratings, [o.id]: n })}
              />
            </div>
          ))}
        </div>
      )
    }
  }
}

function OptionText({ label, description }: { label: string; description?: string }) {
  return (
    <span data-slot="option-text" className="grid flex-1 gap-0.5">
      <span className="text-sm font-medium">{label}</span>
      {description && <span className="text-xs text-muted-foreground">{description}</span>}
    </span>
  )
}

/** A radio group drawn as stars: arrow keys move, and screen readers hear "4 of 5". */
function StarRating({ label, max, value, onChange }: { label: string; max: number; value?: number; onChange: (n: number) => void }) {
  const [hover, setHover] = useState<number>()
  const shown = hover ?? value ?? 0
  return (
    <RadioGroupPrimitive.Root
      aria-label={`Rating for ${label}`}
      value={value ? String(value) : ""}
      onValueChange={(v) => onChange(Number(v))}
      orientation="horizontal"
      className="flex gap-1"
      onMouseLeave={() => setHover(undefined)}
    >
      {Array.from({ length: max }, (_, i) => i + 1).map((n) => (
        <RadioGroupPrimitive.Item
          key={n}
          value={String(n)}
          aria-label={`${n} of ${max}`}
          onMouseEnter={() => setHover(n)}
          className="rounded-md p-1 outline-none focus-visible:ring-3 focus-visible:ring-ring/50"
        >
          <Star
            className={cn(
              "size-7 transition-transform sm:size-6",
              n <= shown ? "fill-chart-3 text-chart-3" : "text-muted-foreground/30",
              hover === n && "scale-110",
            )}
          />
        </RadioGroupPrimitive.Item>
      ))}
    </RadioGroupPrimitive.Root>
  )
}

/** Whether an answer is complete enough to move on; returns the message to show otherwise. */
export function validate(q: Question, a: Answer | undefined): string | undefined {
  if (q.optional && !isAnswered(a)) return undefined
  if (q.method === "rating") {
    const r = a && !Array.isArray(a) ? a : {}
    const missing = q.options.filter((o) => !r[o.id]).length
    return missing ? `Rate every option (${missing} left)` : undefined
  }
  const picked = Array.isArray(a) ? a.length : 0
  if (q.method === "single") return picked ? undefined : "Choose one option"
  const min = q.minChoices ?? 1
  if (picked < min) return min === 1 ? "Choose at least one option" : `Choose at least ${min} options`
  if (q.maxChoices && picked > q.maxChoices) return `Choose at most ${q.maxChoices}`
  return undefined
}
