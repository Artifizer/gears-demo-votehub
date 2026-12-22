import { ChevronRight, Search, SearchX } from "lucide-react"
import { useMemo } from "react"
import { Link, Navigate, useParams, useSearchParams } from "react-router"

import { EmptyState, PageHeader } from "@/components/common/page-header"
import { Badge } from "@/components/ui/badge"
import { Card } from "@/components/ui/card"
import { Input } from "@/components/ui/input"
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select"
import { Skeleton } from "@/components/ui/skeleton"
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from "@/components/ui/table"
import { ROLE_LABELS } from "@/lib/session"
import type { Role } from "@/mocks/types"

import { FieldValue } from "./field-value"
import { useResourceList } from "./queries"
import { fieldDef, resourceDef } from "./registry"

const ALL = "__all"

/** Narrow screens keep the first columns; the rest appear as space allows. */
const colClass = (i: number) => (i >= 3 ? "hidden 2xl:table-cell" : i >= 1 ? "hidden lg:table-cell" : undefined)
const PAGE = 25

/** A generated list for any registered resource: search, filters and pages (OData in the real API). */
export function ResourceListPage() {
  const { resource } = useParams()
  const def = resourceDef(resource)
  const [params, setParams] = useSearchParams()
  const q = params.get("q") ?? ""
  const page = Number(params.get("page") ?? 1)
  const { data } = useResourceList(def?.key ?? "tenants")

  const rows = useMemo(() => {
    if (!data || !def) return []
    const needle = q.trim().toLowerCase()
    return data.filter((row) => {
      if (needle && !def.search.some((k) => String(row[k] ?? "").toLowerCase().includes(needle))) return false
      return def.filters.every((f) => {
        const want = params.get(f.key)
        if (!want) return true
        const v = row[f.key]
        return Array.isArray(v) ? v.includes(want) : v === want
      })
    })
  }, [data, def, q, params])

  if (!def) return <Navigate to="/product" replace />

  const set = (key: string, value: string | undefined) =>
    setParams(
      (p) => {
        if (value) p.set(key, value)
        else p.delete(key)
        p.delete("page")
        return p
      },
      { replace: true },
    )

  const pages = Math.max(1, Math.ceil(rows.length / PAGE))
  const shown = rows.slice((page - 1) * PAGE, page * PAGE)
  const Icon = def.icon

  return (
    <div className="space-y-6">
      <PageHeader
        title={def.plural}
        mock={def.mock}
        description={
          <span className="flex flex-wrap items-center gap-x-2 gap-y-1">
            {def.description}
            <span aria-hidden>·</span>
            <span>
              registered by <span className="font-medium text-foreground">{def.gear}</span>
            </span>
          </span>
        }
      />

      <div className="flex flex-col gap-2 md:flex-row md:items-center">
        <div className="relative flex-1 md:max-w-sm">
          <Search className="pointer-events-none absolute top-1/2 left-2.5 size-4 -translate-y-1/2 text-muted-foreground" />
          <Input
            aria-label={`Search ${def.noun ?? def.plural.toLowerCase()}`}
            placeholder={`Search by ${def.search.slice(0, 3).map((k) => fieldDef(def, k).label.toLowerCase()).join(", ")}`}
            className="pl-8"
            value={q}
            onChange={(e) => set("q", e.target.value || undefined)}
          />
        </div>
        <div className="flex flex-wrap gap-2">
          {def.filters.map((f) => (
            <Select key={f.key} value={params.get(f.key) ?? ALL} onValueChange={(v) => set(f.key, v === ALL ? undefined : v)}>
              <SelectTrigger aria-label={f.label} className="min-w-36">
                <SelectValue />
              </SelectTrigger>
              <SelectContent>
                <SelectItem value={ALL}>Any {f.label.toLowerCase()}</SelectItem>
                {f.options.map((o) => (
                  <SelectItem key={o} value={o}>
                    <span className="capitalize">{ROLE_LABELS[o as Role] ?? o.replace(/_/g, " ")}</span>
                  </SelectItem>
                ))}
              </SelectContent>
            </Select>
          ))}
        </div>
        <span className="text-sm text-muted-foreground md:ml-auto">
          {data ? `${rows.length} of ${data.length}` : "Loading…"}
        </span>
      </div>

      <Card className="overflow-hidden py-0">
        <Table>
          <TableHeader>
            <TableRow className="bg-muted/40 hover:bg-muted/40">
              <TableHead className="pl-4">{def.label}</TableHead>
              {def.columns.map((c, i) => (
                <TableHead key={c} className={colClass(i)}>
                  {fieldDef(def, c).label}
                </TableHead>
              ))}
              <TableHead className="w-8" />
            </TableRow>
          </TableHeader>
          <TableBody>
            {!data &&
              Array.from({ length: 6 }, (_, i) => (
                <TableRow key={i}>
                  <TableCell colSpan={def.columns.length + 2} className="pl-4">
                    <Skeleton className="h-8 w-full" />
                  </TableCell>
                </TableRow>
              ))}
            {shown.map((row) => (
              <TableRow key={row.id} className="group relative">
                <TableCell className="min-w-56 pl-4">
                  <Link
                    to={`/product/${def.key}/${row.id}`}
                    className="flex items-center gap-3 after:absolute after:inset-0 focus-visible:outline-none"
                  >
                    <span className="flex size-8 shrink-0 items-center justify-center rounded-md bg-muted text-muted-foreground">
                      <Icon className="size-4" />
                    </span>
                    <span className="grid max-w-80 min-w-0 leading-tight">
                      <span className="truncate font-medium group-hover:underline">{String(row[def.titleKey])}</span>
                      {def.subtitleKey && (
                        <span className="truncate text-xs text-muted-foreground">{String(row[def.subtitleKey] ?? "")}</span>
                      )}
                    </span>
                  </Link>
                </TableCell>
                {def.columns.map((c, i) => (
                  <TableCell key={c} className={colClass(i)}>
                    <FieldValue field={fieldDef(def, c)} value={row[c]} compact />
                  </TableCell>
                ))}
                <TableCell className="pr-4">
                  <ChevronRight className="size-4 text-muted-foreground" />
                </TableCell>
              </TableRow>
            ))}
          </TableBody>
        </Table>
        {data && rows.length === 0 && (
          <div className="p-8">
            <EmptyState icon={<SearchX />} title={`No ${def.noun ?? def.plural.toLowerCase()} match`}>
              Try another search or clear the filters.
            </EmptyState>
          </div>
        )}
      </Card>

      {pages > 1 && (
        <div className="flex items-center justify-end gap-2 text-sm">
          <Badge variant="outline" className="tabular font-normal">
            Page {page} of {pages}
          </Badge>
          {Array.from({ length: pages }, (_, i) => i + 1).map((p) => (
            <Link
              key={p}
              aria-current={p === page ? "page" : undefined}
              to={{ search: new URLSearchParams({ ...Object.fromEntries(params), page: String(p) }).toString() }}
              className="rounded-md px-2.5 py-1 hover:bg-muted aria-[current=page]:bg-primary aria-[current=page]:text-primary-foreground"
            >
              {p}
            </Link>
          ))}
        </div>
      )}
    </div>
  )
}
