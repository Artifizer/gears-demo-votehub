import { Lock, Plus, Search, Vote } from "lucide-react"
import { useState } from "react"
import { Link, useSearchParams } from "react-router"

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
import { KIND, KINDS } from "@/features/elections/kind"
import { date, number } from "@/lib/format"
import { tenantById } from "@/api/directory"
import type { ElectionKind, ElectionStatus } from "@/api/types"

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
  const { canManageElections, isLimited } = useAdminContext()
  const elections = useElections()
  const license = useLicense()
  const [status, setStatus] = useState<(typeof FILTERS)[number]["value"]>("all")
  const [collection, setCollection] = useState("all")
  // In the address, so that the menu can link to each type.
  const [params, setParams] = useSearchParams()
  const kind = KINDS.find((k) => k === params.get("type")) ?? "all"
  const setKind = (k: "all" | ElectionKind) => setParams(k === "all" ? {} : { type: k })
  const [q, setQ] = useState("")

  const list = (elections.data ?? []).filter((e) => kind === "all" || e.kind === kind)
  const collectionNames = [...new Set(list.map((e) => e.collection).filter(Boolean))].sort()
  const rows = list
    .filter((e) => status === "all" || e.status === status)
    .filter((e) => collection === "all" || e.collection === collection)
    .filter((e) => e.title.toLowerCase().includes(q.toLowerCase()))
    .sort((a, b) => b.opensAt.localeCompare(a.opensAt))
  const lic = license.data

  return (
    <div className="space-y-6">
      <PageHeader
        title={kind === "all" ? "Voting" : KIND[kind].plural}
        description={kind !== "all" ? KIND[kind].body : isLimited ? "Activities in the collections assigned to you." : "Elections, polls and surveys of your organization and its units."}
        mock={isMock("elections")}
        actions={
          canManageElections && (
            <Button asChild>
              <Link to={kind === "all" ? "/admin/elections/new" : `/admin/elections/new?type=${kind}`}>
                <Plus /> New{kind !== "all" && ` ${KIND[kind].noun}`}
              </Link>
            </Button>
          )
        }
      />

      {lic && (
        <div className="flex flex-col gap-3 rounded-xl border bg-card px-4 py-3 sm:flex-row sm:items-center">
          <div className="flex-1">
            <p className="text-sm font-medium">
              {lic.usage.activeElections} of {lic.plan.activeElections} active activities
            </p>
            <p className="text-xs text-muted-foreground">
              {lic.plan.name} plan · scheduled and open activities count against the limit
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
          <Select value={kind} onValueChange={(v) => setKind(v as typeof kind)}>
            <SelectTrigger className="w-32" aria-label="Type">
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              <SelectItem value="all">All types</SelectItem>
              {KINDS.map((k) => (
                <SelectItem key={k} value={k}>
                  {KIND[k].label}
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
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
            <Input value={q} onChange={(e) => setQ(e.target.value)} placeholder="Search by title" className="pl-8" aria-label="Search activities" />
          </div>
        </div>
      </div>

      {elections.isPending ? (
        <Skeleton className="h-80 rounded-xl" />
      ) : rows.length === 0 ? (
        <EmptyState icon={<Vote className="size-5" />} title="Nothing matches">
          Try another status, type or collection, or clear the search.
        </EmptyState>
      ) : (
        <Card className="overflow-hidden py-0">
          <Table>
            <TableHeader className="bg-muted/40">
              <TableRow>
                <TableHead className="pl-6">{kind === "all" ? "Title" : KIND[kind].label}</TableHead>
                {collectionNames.length > 0 && <TableHead className="hidden md:table-cell">Collection</TableHead>}
                <TableHead>Status</TableHead>
                {kind === "election" && <TableHead className="hidden lg:table-cell">Quorum</TableHead>}
                {kind === "poll" && <TableHead className="hidden lg:table-cell">Results</TableHead>}
                <TableHead className="hidden xl:table-cell">Window</TableHead>
                <TableHead className="hidden w-48 sm:table-cell">{COUNTS_TURNOUT ? KIND[kind === "all" ? "election" : kind].turnout : "Voters"}</TableHead>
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
                      {kind === "all" && `${KIND[e.kind].label} · `}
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
                  {kind === "election" && (
                    <TableCell className="tabular hidden text-xs text-muted-foreground lg:table-cell">{e.quorumPercent ? `${e.quorumPercent}%` : "None"}</TableCell>
                  )}
                  {kind === "poll" && (
                    <TableCell className="hidden text-xs text-muted-foreground lg:table-cell">{e.resultsVisibility === "live" ? "Live" : "After release"}</TableCell>
                  )}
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
