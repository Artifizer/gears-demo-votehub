import { Lock, Plus, Search, Vote } from "lucide-react"
import { useState } from "react"
import { Link } from "react-router"

import { COUNTS_TURNOUT, isMock } from "@/api/mode"
import { EmptyState, PageHeader } from "@/components/common/page-header"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import { Card } from "@/components/ui/card"
import { Input } from "@/components/ui/input"
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select"
import { Skeleton } from "@/components/ui/skeleton"
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from "@/components/ui/table"
import { Tabs, TabsList, TabsTrigger } from "@/components/ui/tabs"
import { StatusBadge } from "@/features/elections/election-meta"
import { date, number } from "@/lib/format"
import { tenantById } from "@/mocks/api"
import type { ElectionStatus } from "@/mocks/types"

import { Meter, useAdminContext } from "../common"
import { useElections, useLicense } from "../queries"
import { ElectionRowMenu } from "./election-actions"

const FILTERS: { value: "all" | ElectionStatus; label: string }[] = [
  { value: "all", label: "All" },
  { value: "draft", label: "Drafts" },
  { value: "scheduled", label: "Scheduled" },
  { value: "open", label: "Open" },
  { value: "closed", label: "Closed" },
  { value: "released", label: "Released" },
]

export function ElectionsListPage() {
  const { canManageElections, roles } = useAdminContext()
  const elections = useElections()
  const license = useLicense()
  const [status, setStatus] = useState<(typeof FILTERS)[number]["value"]>("all")
  const [collection, setCollection] = useState("all")
  const [q, setQ] = useState("")

  const list = elections.data ?? []
  const collectionNames = [...new Set(list.map((e) => e.collection).filter(Boolean))].sort()
  const rows = list
    .filter((e) => status === "all" || e.status === status)
    .filter((e) => collection === "all" || e.collection === collection)
    .filter((e) => e.title.toLowerCase().includes(q.toLowerCase()))
    .sort((a, b) => b.opensAt.localeCompare(a.opensAt))
  const lic = license.data
  // Collections, and roles limited to them, exist only in the mock so far.
  const scoped = isMock("elections") && roles.includes("election_manager") && !roles.includes("tenant_admin")

  return (
    <div className="space-y-6">
      <PageHeader
        title="Elections"
        description={scoped ? "Elections in the collections assigned to you." : "Every election of your organization and its faculties."}
        mock={isMock("elections")}
        actions={
          canManageElections && (
            <Button asChild>
              <Link to="/admin/elections/new">
                <Plus /> New election
              </Link>
            </Button>
          )
        }
      />

      {lic && (
        <div className="flex flex-col gap-3 rounded-xl border bg-card px-4 py-3 sm:flex-row sm:items-center">
          <div className="flex-1">
            <p className="text-sm font-medium">
              {lic.usage.activeElections} of {lic.plan.activeElections} active elections
            </p>
            <p className="text-xs text-muted-foreground">
              {lic.plan.name} plan · scheduled and open elections count against the limit
            </p>
          </div>
          <Meter value={lic.usage.activeElections} max={lic.plan.activeElections} className="sm:w-48" />
        </div>
      )}

      <div className="flex flex-col gap-3 xl:flex-row xl:items-center">
        <Tabs className="max-w-full overflow-x-auto" value={status} onValueChange={(v) => setStatus(v as typeof status)}>
          <TabsList>
            {FILTERS.map((f) => (
              <TabsTrigger key={f.value} value={f.value}>
                {f.label}
                <span className="tabular ml-1 text-muted-foreground">
                  {f.value === "all" ? list.length : list.filter((e) => e.status === f.value).length}
                </span>
              </TabsTrigger>
            ))}
          </TabsList>
        </Tabs>
        <div className="flex flex-1 gap-2 xl:justify-end">
          {collectionNames.length > 0 && <Select value={collection} onValueChange={setCollection}>
            <SelectTrigger className="w-44" aria-label="Collection">
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              <SelectItem value="all">All collections</SelectItem>
              {collectionNames.map((c) => (
                <SelectItem key={c} value={c}>
                  {c}
                </SelectItem>
              ))}
            </SelectContent>
          </Select>}
          <div className="relative flex-1 xl:max-w-64">
            <Search className="absolute top-1/2 left-2.5 size-4 -translate-y-1/2 text-muted-foreground" />
            <Input value={q} onChange={(e) => setQ(e.target.value)} placeholder="Search elections" className="pl-8" aria-label="Search elections" />
          </div>
        </div>
      </div>

      {elections.isPending ? (
        <Skeleton className="h-80 rounded-xl" />
      ) : rows.length === 0 ? (
        <EmptyState icon={<Vote className="size-5" />} title="No elections match">
          Try another status or collection, or clear the search.
        </EmptyState>
      ) : (
        <Card className="overflow-hidden py-0">
          <Table>
            <TableHeader className="bg-muted/40">
              <TableRow>
                <TableHead className="pl-6">Election</TableHead>
                {collectionNames.length > 0 && <TableHead className="hidden md:table-cell">Collection</TableHead>}
                <TableHead>Status</TableHead>
                <TableHead className="hidden xl:table-cell">Window</TableHead>
                <TableHead className="hidden w-48 sm:table-cell">{COUNTS_TURNOUT ? "Turnout" : "Voters"}</TableHead>
                <TableHead className="w-12 pr-4" />
              </TableRow>
            </TableHeader>
            <TableBody>
              {rows.map((e) => (
                <TableRow key={e.id}>
                  <TableCell className="py-3 pl-6">
                    <Link to={`/admin/elections/${e.id}`} className="font-medium hover:underline">
                      {e.title}
                    </Link>
                    <p className="flex items-center gap-1.5 text-xs text-muted-foreground">
                      {tenantById(e.tenantId)?.name}
                      {e.secrecy === "secret" && <Lock className="size-3" aria-label="Secret ballot" />}
                    </p>
                  </TableCell>
                  {collectionNames.length > 0 && <TableCell className="hidden md:table-cell">
                    {e.collection && (
                      <Badge variant="outline" className="font-normal">
                        {e.collection}
                      </Badge>
                    )}
                  </TableCell>}
                  <TableCell>
                    <StatusBadge status={e.status} />
                  </TableCell>
                  <TableCell className="hidden text-xs text-muted-foreground xl:table-cell">
                    {date(e.opensAt)} – {date(e.closesAt)}
                  </TableCell>
                  <TableCell className="hidden sm:table-cell">
                    {e.status === "draft" || e.status === "scheduled" || !COUNTS_TURNOUT ? (
                      <span className="text-xs text-muted-foreground">{e.eligibleCount ? `${number(e.eligibleCount)} eligible` : isMock("elections") ? "No audience yet" : "Counted at opening"}</span>
                    ) : (
                      <div className="space-y-1">
                        <div className="h-1.5 overflow-hidden rounded-full bg-muted">
                          <div className="h-full rounded-full bg-primary" style={{ width: `${e.eligibleCount ? (e.votedCount / e.eligibleCount) * 100 : 0}%` }} />
                        </div>
                        <p className="tabular text-xs text-muted-foreground">
                          {number(e.votedCount)} / {number(e.eligibleCount)}
                        </p>
                      </div>
                    )}
                  </TableCell>
                  <TableCell className="pr-4 text-right">
                    <ElectionRowMenu election={e} />
                  </TableCell>
                </TableRow>
              ))}
            </TableBody>
          </Table>
        </Card>
      )}
    </div>
  )
}
