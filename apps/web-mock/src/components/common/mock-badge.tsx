import { FlaskConical } from "lucide-react"

import { Badge } from "@/components/ui/badge"
import { Tooltip, TooltipContent, TooltipTrigger } from "@/components/ui/tooltip"
import { cn } from "@/lib/utils"

/** Marks data served by the mock API until the gear behind it is built (PRD §12.1). */
export function MockBadge({ className, compact = false }: { className?: string; compact?: boolean }) {
  return (
    <Tooltip>
      <TooltipTrigger asChild>
        <Badge
          variant="outline"
          className={cn(
            "gap-1 border-dashed border-warning/60 bg-warning/10 font-mono text-[10px] tracking-wider text-[oklch(0.5_0.12_60)] uppercase dark:text-warning",
            compact && "px-1.5",
            className,
          )}
        >
          <FlaskConical className="size-3" />
          Mock
        </Badge>
      </TooltipTrigger>
      <TooltipContent>Mock data — the gear behind this screen arrives in plan phase 7</TooltipContent>
    </Tooltip>
  )
}
