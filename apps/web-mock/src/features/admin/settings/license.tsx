import { Check, Minus, Sparkles } from "lucide-react"
import { useState } from "react"

import { PageHeader } from "@/components/common/page-header"
import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
} from "@/components/ui/alert-dialog"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import { Card, CardContent, CardDescription, CardFooter, CardHeader, CardTitle } from "@/components/ui/card"
import { Skeleton } from "@/components/ui/skeleton"
import { number } from "@/lib/format"
import { cn } from "@/lib/utils"
import { adminApi } from "@/api/admin"
import { isMock } from "@/api/mode"
import { MockBadge } from "@/components/common/mock-badge"
import type { Plan } from "@/mocks/admin-data"

import { Meter, useAdminContext, useAdminMutation } from "../common"
import { useLicense } from "../queries"

/** Licence and usage (PRD §10, VH-TA-010). Prices are illustrative; there is no payment (PRD D1). */
export function LicensePage() {
  const { user } = useAdminContext()
  const license = useLicense()
  const [target, setTarget] = useState<Plan>()
  const change = useAdminMutation(
    async (p: Plan) => {
      await adminApi.changePlan(user.id, license.data?.account?.id ?? "", p.id)
      return p.name
    },
    (name) => `Plan changed to ${name}`,
  )

  if (license.isPending || !license.data) return <Skeleton className="h-[480px] rounded-xl" />
  const { plan, plans, usage, account } = license.data
  const rank = (p: Plan) => plans.findIndex((x) => x.id === p.id)

  const meters = [
    { label: "Active activities", value: usage.activeElections, max: plan.activeElections, hint: "Scheduled and open" },
    { label: "Largest active electorate", value: usage.largestElection, max: plan.votersPerElection, hint: "Voters per activity" },
  ]

  return (
    <div className="space-y-8">
      <PageHeader title="License & usage" description={`The plan of ${account?.name} applies to all its units.`} mock={isMock("licensing")} />

      <Card className="overflow-hidden">
        <div className="grid gap-6 p-6 md:grid-cols-[1fr_2fr]">
          <div className="space-y-2">
            <p className="text-xs font-medium tracking-wide text-muted-foreground uppercase">Current plan</p>
            <p className="font-heading text-3xl font-semibold tracking-tight">{plan.name}</p>
            <p className="text-sm text-muted-foreground">{plan.tagline}</p>
            <p className="text-sm">
              <span className="text-2xl font-semibold">${plan.price}</span>
              <span className="text-muted-foreground"> / month</span>
            </p>
          </div>
          <div className="grid gap-4 sm:grid-cols-2">
            <p className="flex items-center gap-2 text-xs font-medium tracking-wide text-muted-foreground uppercase sm:col-span-2">
              Usage {isMock("elections") && <MockBadge />}
            </p>
            {meters.map((m) => (
              <div key={m.label} className="space-y-2 rounded-xl border p-4">
                <p className="text-sm text-muted-foreground">{m.label}</p>
                <p className="tabular text-xl font-semibold">
                  {number(m.value)} <span className="text-sm font-normal text-muted-foreground">/ {number(m.max)}</span>
                </p>
                <Meter value={m.value} max={m.max} />
                <p className="text-xs text-muted-foreground">{m.hint}</p>
              </div>
            ))}
            <div className="space-y-1 rounded-xl border p-4">
              <p className="text-sm text-muted-foreground">Secret ballots</p>
              <p className="text-xl font-semibold">{plan.secretBallots ? "Included" : "Not included"}</p>
              <p className="text-xs text-muted-foreground">{usage.secretElections} active secret activities</p>
            </div>
            <div className="space-y-1 rounded-xl border p-4">
              <p className="flex items-center gap-2 text-sm text-muted-foreground">
                Ballots cast {!isMock("elections") && isMock("results") && <MockBadge compact />}
              </p>
              <p className="tabular text-xl font-semibold">{number(usage.ballotsThisMonth)}</p>
              <p className="text-xs text-muted-foreground">All activities, not metered</p>
            </div>
          </div>
        </div>
      </Card>

      <section className="space-y-4">
        <h2 className="text-sm font-semibold">Compare plans</h2>
        <div className="grid gap-4 lg:grid-cols-3">
          {plans.map((p) => {
            const current = p.id === plan.id
            const up = rank(p) > rank(plan)
            return (
              <Card key={p.id} className={cn("relative overflow-visible", current && "border-primary ring-1 ring-primary")}>
                {p.id === "town_hall" && (
                  <Badge className="absolute -top-2.5 left-6 gap-1">
                    <Sparkles className="size-3" /> Most popular
                  </Badge>
                )}
                <CardHeader>
                  <CardTitle>{p.name}</CardTitle>
                  <CardDescription>{p.tagline}</CardDescription>
                  <p className="pt-2">
                    <span className="text-3xl font-semibold tracking-tight">${p.price}</span>
                    <span className="text-sm text-muted-foreground"> / month</span>
                  </p>
                </CardHeader>
                <CardContent>
                  <ul className="space-y-2 text-sm">
                    <Feature ok>{number(p.votersPerElection)} voters per activity</Feature>
                    <Feature ok>
                      {p.activeElections} active {p.activeElections > 1 ? "activities" : "activity"}
                    </Feature>
                    <Feature ok={p.secretBallots}>Secret ballots</Feature>
                    <Feature ok>Live turnout dashboards</Feature>
                    <Feature ok>Webhooks</Feature>
                  </ul>
                </CardContent>
                <CardFooter>
                  {current ? (
                    <Button variant="secondary" className="w-full" disabled>
                      Current plan
                    </Button>
                  ) : (
                    <Button variant={up ? "default" : "outline"} className="w-full" onClick={() => setTarget(p)}>
                      {up ? "Upgrade" : "Downgrade"} to {p.name}
                    </Button>
                  )}
                </CardFooter>
              </Card>
            )
          })}
        </div>
        <p className="text-xs text-muted-foreground">Prices are illustrative; the demo takes no payment.</p>
      </section>

      <AlertDialog open={!!target} onOpenChange={(o) => !o && setTarget(undefined)}>
        <AlertDialogContent>
          <AlertDialogHeader>
            <AlertDialogTitle>Change plan to {target?.name}?</AlertDialogTitle>
            <AlertDialogDescription>
              {target && rank(target) < rank(plan)
                ? "Limits drop immediately for new activities. Activities already open keep running under the old limits."
                : "New limits apply immediately to the account and all its units."}
            </AlertDialogDescription>
          </AlertDialogHeader>
          <AlertDialogFooter>
            <AlertDialogCancel>Cancel</AlertDialogCancel>
            <AlertDialogAction onClick={() => target && change.mutate(target)}>Change plan</AlertDialogAction>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>
    </div>
  )
}

function Feature({ ok, children }: { ok: boolean; children: React.ReactNode }) {
  return (
    <li className={cn("flex items-center gap-2", !ok && "text-muted-foreground")}>
      {ok ? <Check className="size-4 text-primary" /> : <Minus className="size-4" />}
      {children}
    </li>
  )
}
