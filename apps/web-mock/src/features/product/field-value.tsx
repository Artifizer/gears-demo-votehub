import { Check, EyeOff, Minus } from "lucide-react"

import { Badge } from "@/components/ui/badge"
import { StatusBadge } from "@/features/elections/election-meta"
import { dateTime, number, relativeTime } from "@/lib/format"
import { ROLE_LABELS } from "@/lib/session"
import { cn } from "@/lib/utils"
import type { ElectionStatus, Role } from "@/mocks/types"

import type { FieldDef } from "./registry"

const ELECTION_STATUSES = ["draft", "scheduled", "open", "closed", "released"]
const TONE: Record<string, string> = {
  active: "bg-success/12 text-[oklch(0.45_0.12_160)] dark:text-success",
  suspended: "bg-destructive/10 text-destructive",
  invited: "bg-chart-5/12 text-[oklch(0.45_0.12_235)] dark:text-chart-5",
  disabled: "bg-muted text-muted-foreground",
}

/** Renders a value by its schema type; secrets render as a fixed mask whatever the value. */
export function FieldValue({ field, value, compact }: { field: FieldDef; value: unknown; compact?: boolean }) {
  if (field.type === "secret") {
    return (
      <span className="inline-flex items-center gap-1.5 text-muted-foreground">
        <EyeOff className="size-3.5" />
        <span className="text-xs">Never shown</span>
      </span>
    )
  }
  if (value === undefined || value === null || value === "") return <span className="text-muted-foreground">—</span>
  switch (field.type) {
    case "enum": {
      const v = String(value)
      if (ELECTION_STATUSES.includes(v)) return <StatusBadge status={v as ElectionStatus} />
      return (
        <Badge variant="secondary" className={cn(v === v.toLowerCase() && "capitalize", TONE[v])}>
          {v.replace(/_/g, " ")}
        </Badge>
      )
    }
    case "number":
      return <span className="tabular">{number(Number(value))}</span>
    case "datetime":
      return <span title={dateTime(String(value))}>{compact ? relativeTime(String(value)) : dateTime(String(value))}</span>
    case "bool":
      return value ? <Check className="size-4 text-primary" aria-label="Yes" /> : <Minus className="size-4 text-muted-foreground" aria-label="No" />
    case "tags": {
      const list = (value as string[]).map((t) => ROLE_LABELS[t as Role] ?? t)
      if (list.length === 0) return <span className="text-muted-foreground">—</span>
      const shown = compact ? list.slice(0, 2) : list
      return (
        <span className="flex flex-wrap gap-1">
          {shown.map((t) => (
            <Badge key={t} variant="outline" className="font-normal">
              {t}
            </Badge>
          ))}
          {compact && list.length > 2 && <span className="text-xs text-muted-foreground">+{list.length - 2}</span>}
        </span>
      )
    }
    case "longtext":
      return <span className={cn("whitespace-pre-wrap", compact && "line-clamp-1")}>{String(value)}</span>
    default:
      return <span className={cn(field.key === "id" && "font-mono text-xs")}>{String(value)}</span>
  }
}
