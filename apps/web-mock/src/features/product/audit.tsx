import { ArrowRight, Search } from "lucide-react"
import { useState } from "react"
import { Link } from "react-router"

import { isMock } from "@/api/mode"
import { PageHeader } from "@/components/common/page-header"
import { Badge } from "@/components/ui/badge"
import { Card } from "@/components/ui/card"
import { Input } from "@/components/ui/input"
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select"
import { Skeleton } from "@/components/ui/skeleton"
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from "@/components/ui/table"
import { PersonChip, personName } from "@/features/admin/common"
import { dateTime, relativeTime } from "@/lib/format"

import { useProductAudit } from "./queries"
import { REGISTRY, resourceDef } from "./registry"

const ALL = "__all"

/** Every product-admin write, with its reason (VH-SA-011). */
export function ProductAuditPage() {
  const { data } = useProductAudit()
  const [q, setQ] = useState("")
  const [resource, setResource] = useState(ALL)
  const rows = (data ?? [])
    .filter((r) => resource === ALL || r.resource === resource)
    .filter((r) => `${personName(r.actorId)} ${r.action} ${r.label} ${r.reason}`.toLowerCase().includes(q.toLowerCase()))

  return (
    <div className="space-y-6">
      <PageHeader title="Audit" description="Every product-admin write across tenants, with the reason given." mock={isMock("product-admin")} />
      <div className="flex flex-col gap-2 sm:flex-row sm:items-center">
        <div className="relative sm:w-80">
          <Search className="absolute top-1/2 left-2.5 size-4 -translate-y-1/2 text-muted-foreground" />
          <Input className="pl-8" placeholder="Search actor, resource or reason" value={q} onChange={(e) => setQ(e.target.value)} aria-label="Search audit" />
        </div>
        <Select value={resource} onValueChange={setResource}>
          <SelectTrigger aria-label="Resource" className="min-w-40">
            <SelectValue />
          </SelectTrigger>
          <SelectContent>
            <SelectItem value={ALL}>All resources</SelectItem>
            {REGISTRY.map((r) => (
              <SelectItem key={r.key} value={r.key}>
                {r.plural}
              </SelectItem>
            ))}
          </SelectContent>
        </Select>
        <span className="text-sm text-muted-foreground sm:ml-auto">{data && `${rows.length} records`}</span>
      </div>
      {!data ? (
        <Skeleton className="h-80 rounded-xl" />
      ) : (
        <Card className="overflow-hidden py-0">
          <Table>
            <TableHeader className="bg-muted/40">
              <TableRow>
                <TableHead className="pl-4 md:pl-6">When</TableHead>
                <TableHead className="hidden md:table-cell">Actor</TableHead>
                <TableHead>Change</TableHead>
                <TableHead className="hidden lg:table-cell">Reason</TableHead>
              </TableRow>
            </TableHeader>
            <TableBody>
              {rows.map((r) => (
                <TableRow key={r.id}>
                  <TableCell className="py-3 pl-4 align-top text-sm text-muted-foreground md:pl-6 md:whitespace-nowrap" title={dateTime(r.at)}>
                    {relativeTime(r.at)}
                  </TableCell>
                  <TableCell className="hidden align-top md:table-cell">
                    <PersonChip name={personName(r.actorId)} />
                  </TableCell>
                  <TableCell className="space-y-1.5 align-top whitespace-normal">
                    <p className="text-xs text-muted-foreground md:hidden">{personName(r.actorId)}</p>
                    <p className="text-sm">
                      {r.action} ·{" "}
                      <Link to={`/product/${r.resource}/${r.resourceId}`} className="font-medium hover:underline">
                        {r.label}
                      </Link>{" "}
                      <Badge variant="outline" className="ml-1 font-normal">
                        {resourceDef(r.resource)?.label}
                      </Badge>
                    </p>
                    <ul className="space-y-0.5 text-xs text-muted-foreground">
                      {r.changes.map((c) => (
                        <li key={c.field} className="flex flex-wrap items-center gap-1">
                          <code className="font-mono">{c.field}</code>
                          <span className="line-through">{String(c.from ?? "—")}</span>
                          <ArrowRight className="size-3" />
                          <span className="text-foreground">{String(c.to ?? "—")}</span>
                        </li>
                      ))}
                    </ul>
                    {r.error && <p className="text-xs text-destructive">{r.error}</p>}
                    <p className="text-xs italic text-muted-foreground lg:hidden">“{r.reason}”</p>
                  </TableCell>
                  <TableCell className="hidden max-w-72 align-top text-sm whitespace-normal text-muted-foreground lg:table-cell">{r.reason}</TableCell>
                </TableRow>
              ))}
            </TableBody>
          </Table>
        </Card>
      )}
    </div>
  )
}
