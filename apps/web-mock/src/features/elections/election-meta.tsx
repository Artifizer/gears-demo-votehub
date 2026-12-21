import { CalendarClock, CheckCircle2, CircleDot, Clock, FileEdit, Lock, Users } from "lucide-react"
import type { ReactNode } from "react"

import { Badge } from "@/components/ui/badge"
import { Tooltip, TooltipContent, TooltipTrigger } from "@/components/ui/tooltip"
import { cn } from "@/lib/utils"
import type { ElectionStatus, Secrecy } from "@/mocks/types"

const STATUS: Record<ElectionStatus, { label: string; className: string; icon: ReactNode }> = {
  draft: { label: "Draft", className: "bg-muted text-muted-foreground", icon: <FileEdit /> },
  scheduled: {
    label: "Scheduled",
    className: "bg-chart-5/12 text-info-strong",
    icon: <CalendarClock />,
  },
  open: {
    label: "Open",
    className: "bg-success/12 text-success-strong",
    icon: <CircleDot />,
  },
  closed: {
    label: "Closed",
    className: "bg-warning/15 text-warning-strong",
    icon: <Clock />,
  },
  released: { label: "Released", className: "bg-primary/10 text-primary", icon: <CheckCircle2 /> },
}

export function StatusBadge({ status, className }: { status: ElectionStatus; className?: string }) {
  const s = STATUS[status]
  return (
    <Badge variant="secondary" className={cn("gap-1 border-transparent [&>svg]:size-3", s.className, className)}>
      {s.icon}
      {s.label}
    </Badge>
  )
}

export function SecrecyBadge({ secrecy }: { secrecy: Secrecy }) {
  return secrecy === "secret" ? (
    <Tooltip>
      <TooltipTrigger asChild>
        <Badge variant="outline" className="gap-1 text-muted-foreground [&>svg]:size-3">
          <Lock />
          Secret ballot
        </Badge>
      </TooltipTrigger>
      <TooltipContent>Your choices are stored apart from your participation; only your receipt is kept</TooltipContent>
    </Tooltip>
  ) : (
    <Badge variant="outline" className="gap-1 text-muted-foreground [&>svg]:size-3">
      <Users />
      Open ballot
    </Badge>
  )
}

/** Small "Live" pill for screens fed by the results stream (DESIGN §13, fake stream in the mock). */
export function LiveIndicator({ className }: { className?: string }) {
  return (
    <span className={cn("inline-flex items-center gap-1.5 text-xs font-medium text-muted-foreground", className)}>
      <span className="relative flex size-2">
        <span className="absolute inline-flex size-full animate-ping rounded-full bg-success opacity-60" />
        <span className="relative inline-flex size-2 rounded-full bg-success" />
      </span>
      Live
    </span>
  )
}
