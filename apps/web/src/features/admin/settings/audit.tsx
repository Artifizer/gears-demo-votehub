import { Search, ShieldCheck } from "lucide-react"
import { useState } from "react"

import { PageHeader } from "@/components/common/page-header"
import { Badge } from "@/components/ui/badge"
import { Card } from "@/components/ui/card"
import { Input } from "@/components/ui/input"
import { Skeleton } from "@/components/ui/skeleton"
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from "@/components/ui/table"
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group"
import { dateTime, relativeTime } from "@/lib/format"
import { tenantById } from "@/api/directory"

import { PersonChip, personName } from "../common"
import { useAudit } from "../queries"

/** Audit and event history (VH-TA-012). Ballot choices are never recorded here. */
export function AuditPage() {
  const audit = useAudit()
  const [q, setQ] = useState("")
  const [kind, setKind] = useState<"all" | "lifecycle" | "admin">("all")
  const rows = (audit.data ?? [])
    .filter((a) => kind === "all" || (kind === "lifecycle" ? !!a.eventType : !a.eventType))
    .filter((a) => `${personName(a.actorId)} ${a.action} ${a.target} ${a.detail ?? ""}`.toLowerCase().includes(q.toLowerCase()))

  return (
    <div className="space-y-6">
      <PageHeader title="Audit" description="Who changed what, and every voting lifecycle event." mock />
      <div className="flex flex-col gap-3 sm:flex-row sm:items-center">
        <ToggleGroup type="single" value={kind} onValueChange={(v) => v && setKind(v as typeof kind)} variant="outline" size="sm">
          <ToggleGroupItem value="all">All</ToggleGroupItem>
          <ToggleGroupItem value="lifecycle">Lifecycle events</ToggleGroupItem>
          <ToggleGroupItem value="admin">Admin changes</ToggleGroupItem>
        </ToggleGroup>
        <div className="relative sm:ml-auto sm:w-72">
          <Search className="absolute top-1/2 left-2.5 size-4 -translate-y-1/2 text-muted-foreground" />
          <Input className="pl-8" placeholder="Search actor, action or target" value={q} onChange={(e) => setQ(e.target.value)} aria-label="Search audit" />
        </div>
      </div>
      {audit.isPending ? (
        <Skeleton className="h-96 rounded-xl" />
      ) : (
        <Card className="overflow-hidden py-0">
          <Table>
            <TableHeader className="bg-muted/40">
              <TableRow>
                <TableHead className="pl-6">When</TableHead>
                <TableHead>Actor</TableHead>
                <TableHead>Action</TableHead>
                <TableHead className="hidden lg:table-cell">Organization</TableHead>
              </TableRow>
            </TableHeader>
            <TableBody>
              {rows.map((a) => (
                <TableRow key={a.id}>
                  <TableCell className="py-3 pl-6 align-top text-sm whitespace-nowrap text-muted-foreground" title={dateTime(a.at)}>
                    {relativeTime(a.at)}
                  </TableCell>
                  <TableCell className="align-top">
                    {a.actorId === "system" ? (
                      <Badge variant="secondary" className="gap-1">
                        <ShieldCheck className="size-3" /> VoteHub
                      </Badge>
                    ) : (
                      <PersonChip name={personName(a.actorId)} />
                    )}
                  </TableCell>
                  <TableCell className="max-w-md align-top whitespace-normal">
                    <p className="text-sm">
                      <span className="font-medium">{a.action}</span> · {a.target}
                    </p>
                    {a.detail && <p className="text-xs text-muted-foreground">{a.detail}</p>}
                    {a.eventType && <p className="mt-1 truncate font-mono text-[11px] text-muted-foreground">{a.eventType}</p>}
                  </TableCell>
                  <TableCell className="hidden align-top text-sm lg:table-cell">{tenantById(a.tenantId)?.name}</TableCell>
                </TableRow>
              ))}
            </TableBody>
          </Table>
        </Card>
      )}
      <p className="flex items-center gap-2 text-xs text-muted-foreground">
        <ShieldCheck className="size-3.5" /> Ballot choices are never logged, traced, audited or sent in notifications.
      </p>
    </div>
  )
}
