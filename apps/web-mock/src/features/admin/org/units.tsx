import { useQuery } from "@tanstack/react-query"
import { ArrowRightLeft, Building2, GitBranch, Plus } from "lucide-react"
import { useState } from "react"

import { PageHeader } from "@/components/common/page-header"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import { Card, CardContent } from "@/components/ui/card"
import { Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle, DialogTrigger } from "@/components/ui/dialog"
import { Input } from "@/components/ui/input"
import { Label } from "@/components/ui/label"
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select"
import { Skeleton } from "@/components/ui/skeleton"
import { useSession } from "@/lib/session"
import { cn } from "@/lib/utils"
import { adminApi } from "@/api/admin"
import { isMock } from "@/api/mode"
import { accountOf, subtree } from "@/mocks/admin-api"

import { useAdminContext, useAdminMutation } from "../common"

/** The tenants depth first, each with its distance from the top of the list. */
function outline<T extends { id: string; parentId?: string }>(list: T[]): (T & { depth: number })[] {
  const walk = (level: T[], depth: number): (T & { depth: number })[] =>
    level.flatMap((t) => [{ ...t, depth }, ...walk(list.filter((c) => c.parentId === t.id), depth + 1)])
  return walk(list.filter((t) => !list.some((p) => p.id === t.parentId)), 0)
}

/** Units (VH-TA-008): managed tenants under the organization's account, nested as needed. */
export function UnitsPage() {
  const { org, user } = useAdminContext()
  const { setOrganization, organization } = useSession()
  const account = accountOf(org.id)
  const tree = useQuery({ queryKey: ["admin", "units", account?.id], queryFn: () => adminApi.units(account?.id ?? org.id) })
  const rows = outline(tree.data ?? [])
  // A unit can be added wherever the user is an admin, also by inheritance.
  const managed = user.roles.filter((r) => r.role === "tenant_admin").flatMap((r) => subtree(r.tenantId))
  const parents = rows.filter((t) => managed.includes(t.id))
  const [open, setOpen] = useState(false)
  const [name, setName] = useState("")
  const [parentId, setParentId] = useState(org.id)
  const create = useAdminMutation(() => adminApi.createUnit(user.id, parentId, name.trim()), () => `Org unit created: ${name.trim()}`)
  const onOpenChange = (next: boolean) => {
    if (next) {
      setName("")
      setParentId(org.id)
    }
    setOpen(next)
  }

  return (
    <div className="space-y-6">
      <PageHeader
        title="Org Units"
        description="Org units are the parts of your organization, such as faculties, departments or branches. Each has its own users and activities."
        mock={isMock("account-management")}
        actions={
          <Dialog open={open} onOpenChange={onOpenChange}>
            <DialogTrigger asChild>
              <Button>
                <Plus /> New org unit
              </Button>
            </DialogTrigger>
            <DialogContent>
              <DialogHeader>
                <DialogTitle>New org unit</DialogTitle>
                <DialogDescription>Roles granted above a unit also apply in it.</DialogDescription>
              </DialogHeader>
              <div className="grid gap-4">
                <div className="grid gap-2">
                  <Label htmlFor="unit-name">Name</Label>
                  <Input id="unit-name" value={name} onChange={(e) => setName(e.target.value)} placeholder="e.g. Faculty of Medicine" />
                </div>
                <div className="grid gap-2">
                  <Label htmlFor="unit-parent">Part of</Label>
                  <Select value={parentId} onValueChange={setParentId}>
                    <SelectTrigger id="unit-parent" className="w-full">
                      <SelectValue />
                    </SelectTrigger>
                    <SelectContent>
                      {parents.map((t) => (
                        <SelectItem key={t.id} value={t.id}>
                          {t.name}
                        </SelectItem>
                      ))}
                    </SelectContent>
                  </Select>
                </div>
              </div>
              <DialogFooter>
                <Button disabled={name.trim().length < 3 || create.isPending} onClick={() => create.mutate(undefined, { onSuccess: () => setOpen(false) })}>
                  Create org unit
                </Button>
              </DialogFooter>
            </DialogContent>
          </Dialog>
        }
      />
      {tree.isPending ? (
        <Skeleton className="h-72 rounded-xl" />
      ) : (
        <Card className="py-2">
          <CardContent className="px-0">
            <ul className="divide-y">
              {rows.map((t) => (
                <li
                  key={t.id}
                  data-depth={t.depth}
                  className="flex flex-col gap-3 py-4 pr-6 sm:flex-row sm:items-center"
                  style={{ paddingLeft: `${1.5 + Math.min(t.depth, 6) * 1.5}rem` }}
                >
                  <div className="flex flex-1 items-center gap-3">
                    <span className={cn("flex size-9 items-center justify-center rounded-lg", t.kind === "unit" ? "bg-muted text-muted-foreground" : "bg-primary/10 text-primary")}>
                      {t.kind === "unit" ? <GitBranch className="size-4" /> : <Building2 className="size-4" />}
                    </span>
                    <div>
                      <p className="flex items-center gap-2 font-medium">
                        {t.name}
                        {t.id === organization.id && <Badge variant="secondary">Acting here</Badge>}
                      </p>
                      <p className="text-xs text-muted-foreground capitalize">{t.kind}</p>
                    </div>
                  </div>
                  <dl className="flex gap-6 text-sm">
                    {[
                      ["Users", t.users],
                      ["Groups", t.groups],
                      ["Activities", t.elections],
                    ].map(([k, v]) => (
                      <div key={k} className="text-center">
                        <dd className="tabular font-semibold">{v}</dd>
                        <dt className="text-xs text-muted-foreground">{k}</dt>
                      </div>
                    ))}
                  </dl>
                  <Button variant="outline" size="sm" disabled={t.id === organization.id} onClick={() => setOrganization(t.id)}>
                    <ArrowRightLeft /> Act here
                  </Button>
                </li>
              ))}
            </ul>
          </CardContent>
        </Card>
      )}
    </div>
  )
}
