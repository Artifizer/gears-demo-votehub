import { RadioGroup } from "radix-ui"

import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card"
import { MODES, useTheme } from "@/lib/theme"
import { cn } from "@/lib/utils"

import type { SkinId } from "./registry"
import { useSkin } from "./skin-provider"

const choice =
  "flex min-h-11 cursor-pointer items-center gap-3 rounded-lg border p-3 text-left outline-none hover:bg-muted/50 focus-visible:ring-3 focus-visible:ring-ring/50 data-[state=checked]:border-primary data-[state=checked]:bg-primary/5 data-[state=checked]:ring-1 data-[state=checked]:ring-primary"

/** Skin and light/dark choice. The options depend on the panel's audience (see registry.ts). */
export function AppearanceCard() {
  const { skin, options, setSkin } = useSkin()
  const { theme, setTheme } = useTheme()
  return (
    <Card>
      <CardHeader>
        <CardTitle className="text-base">Appearance</CardTitle>
        <CardDescription>How My VoteHub and your ballots look in this browser.</CardDescription>
      </CardHeader>
      <CardContent className="space-y-4">
        <RadioGroup.Root
          aria-label="Skin"
          value={skin.id}
          onValueChange={(id) => setSkin(id as SkinId)}
          className="grid gap-3 sm:grid-cols-2 lg:grid-cols-3"
        >
          {options.map((s) => (
            <RadioGroup.Item key={s.id} value={s.id} className={choice}>
              <SkinPreview id={s.id} />
              <span className="grid">
                <span className="text-sm font-medium">{s.name}</span>
                <span className="text-xs text-muted-foreground">{s.description}</span>
              </span>
            </RadioGroup.Item>
          ))}
        </RadioGroup.Root>
        <RadioGroup.Root aria-label="Mode" value={theme} onValueChange={setTheme} className="grid grid-cols-3 gap-3">
          {MODES.map((m) => (
            <RadioGroup.Item key={m.id} value={m.id} className={cn(choice, "justify-center")}>
              <m.icon className="size-4 max-sm:hidden" />
              <span className="text-sm font-medium">{m.name}</span>
            </RadioGroup.Item>
          ))}
        </RadioGroup.Root>
      </CardContent>
    </Card>
  )
}

/** A thumbnail in the skin's own colours and shapes; it cannot use the active skin's tokens. */
function SkinPreview({ id }: { id: SkinId }) {
  const [ground, band, sheet, mark, radius] = PREVIEW[id]
  const side = id === "classic" || id === "grid" || id === "console"
  return (
    <svg viewBox="0 0 48 36" className="h-9 w-12 shrink-0 rounded-[4px] border" aria-hidden>
      <rect width="48" height="36" fill={ground} />
      {id === "soft" ? (
        <rect x="13" y="28" width="22" height="6" rx="3" fill={band} />
      ) : side ? (
        <rect width="12" height="36" fill={band} />
      ) : (
        <rect width="48" height="8" fill={band} />
      )}
      <rect x={side ? 16 : 6} y={side ? 6 : 12} width={side ? 28 : 36} height="13" rx={radius} fill={sheet} />
      <rect x={side ? 19 : 9} y={side ? 11 : 17} width="14" height="3" rx={Math.min(radius, 1.5)} fill={mark} />
    </svg>
  )
}

const PREVIEW: Record<SkinId, [ground: string, band: string, sheet: string, mark: string, radius: number]> = {
  classic: ["#f8f9fb", "#e4e8f4", "#ffffff", "#4353d0", 3],
  civic: ["#ffffff", "#0a4c9c", "#e3e8ed", "#0a4c9c", 0],
  paper: ["#a9b8b0", "#edc9ca", "#fae3e3", "#1b1717", 0],
  grid: ["#ffffff", "#d0180f", "#ffffff", "#0c0c0c", 0],
  soft: ["#dcebf7", "#0a6a62", "#ffcfa8", "#0a6a62", 5],
  console: ["#f3f4f4", "#cdd1d4", "#ffffff", "#0b5cad", 0],
  campaign: ["#ffd43a", "#ffffff", "#ff9cc0", "#2237d6", 3],
}
