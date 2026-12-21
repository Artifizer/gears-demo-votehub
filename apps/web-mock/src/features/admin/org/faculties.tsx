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
import { Skeleton } from "@/components/ui/skeleton"
import { useSession } from "@/lib/session"
import { cn } from "@/lib/utils"
import { adminApi } from "@/api/admin"
import { isMock } from "@/api/mode"
import { accountOf } from "@/mocks/admin-api"

import { useAdminContext, useAdminMutation } from "../common"

/** Sub-tenants (VH-TA-008): faculties are managed tenants under the university's account. */
export function FacultiesPage() {
  const { org, user } = useAdminContext()
  const { setOrganization, organization } = useSession()
  const account = accountOf(org.id)
  const tree = useQuery({ queryKey: ["admin", "faculties", account?.id], queryFn: () => adminApi.faculties(account?.id ?? org.id) })
  const [open, setOpen] = useState(false)
  const [name, setName] = useState("")
  const create = useAdminMutation(() => adminApi.createFaculty(user.id, account?.id ?? org.id, name), (_r) => `Faculty created: ${name}`)

  return (
    <div className="space-y-6">
      <PageHeader
        title="Faculties"
        description="Faculties are sub-tenants of the university. Roles granted at the university apply in every faculty."
        mock={isMock("account-management")}
        actions={
          <Dialog open={open} onOpenChange={setOpen}>
            <DialogTrigger asChild>
              <Button>
                <Plus /> New faculty
              </Button>
            </DialogTrigger>
            <DialogContent>
              <DialogHeader>
                <DialogTitle>New faculty</DialogTitle>
                <DialogDescription>Creates a managed sub-tenant of {account?.name} in Account Management.</DialogDescription>
              </DialogHeader>
              <div className="grid gap-2">
                <Label htmlFor="f-name">Name</Label>
                <Input id="f-name" value={name} onChange={(e) => setName(e.target.value)} placeholder="e.g. Faculty of Medicine" />
              </div>
              <DialogFooter>
                <Button disabled={name.trim().length < 3 || create.isPending} onClick={() => create.mutate(undefined, { onSuccess: () => { setOpen(false); setName("") } })}>
                  Create faculty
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
              {tree.data?.map((t) => (
                <li key={t.id} className={cn("flex flex-col gap-3 px-6 py-4 sm:flex-row sm:items-center", t.parentId && "sm:pl-14")}>
                  <div className="flex flex-1 items-center gap-3">
                    <span className={cn("flex size-9 items-center justify-center rounded-lg", t.parentId ? "bg-muted text-muted-foreground" : "bg-primary/10 text-primary")}>
                      {t.parentId ? <GitBranch className="size-4" /> : <Building2 className="size-4" />}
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
                      ["Elections", t.elections],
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
