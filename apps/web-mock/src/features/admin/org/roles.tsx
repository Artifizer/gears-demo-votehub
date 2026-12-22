import { Plus, ShieldCheck, Trash2, User, UsersRound } from "lucide-react"
import { useState } from "react"

import { PageHeader } from "@/components/common/page-header"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import { Card } from "@/components/ui/card"
import { Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle, DialogTrigger } from "@/components/ui/dialog"
import { Label } from "@/components/ui/label"
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select"
import { Skeleton } from "@/components/ui/skeleton"
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from "@/components/ui/table"
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group"
import { ROLE_LABELS } from "@/lib/session"
import { adminApi } from "@/api/admin"
import { isLive, isMock } from "@/api/mode"
import { subtree, type AssignmentRow } from "@/mocks/admin-api"
import { tenantById } from "@/mocks/api"
import { tenants } from "@/mocks/data"
import type { Role } from "@/mocks/types"

import { useAdminContext, useAdminMutation } from "../common"
import { useCollections, useDirectory, useGroups, useRoleAssignments } from "../queries"

const TENANT_ROLES: Role[] = ["voter", "election_manager", "tenant_admin", "observer", "auditor"]

/** The choice of no limit to one collection. */
const ALL = "all"

/** Role assignments to users and groups at a tenant (VH-TA-007), on the platform's RBAC. */
export function RolesPage() {
  const assignments = useRoleAssignments()
  const [filter, setFilter] = useState<"all" | "group" | "user">("all")
  const rows = (assignments.data ?? []).filter((a) => filter === "all" || a.kind === filter)

  return (
    <div className="space-y-6">
      <PageHeader
        title="Role assignments"
        description="Roles granted at an organization or unit also apply in the units below it. Assigning a role to a group gives it to every member."
        mock={isMock("access")}
        actions={<AssignRole />}
      />
      <ToggleGroup type="single" value={filter} onValueChange={(v) => v && setFilter(v as typeof filter)} variant="outline" size="sm">
        <ToggleGroupItem value="all">All</ToggleGroupItem>
        <ToggleGroupItem value="group">
          <UsersRound /> Groups
        </ToggleGroupItem>
        <ToggleGroupItem value="user">
          <User /> Users
        </ToggleGroupItem>
      </ToggleGroup>
      {assignments.isPending ? (
        <Skeleton className="h-80 rounded-xl" />
      ) : (
        <Card className="overflow-hidden py-0">
          <Table>
            <TableHeader className="bg-muted/40">
              <TableRow>
                <TableHead className="pl-6">Assigned to</TableHead>
                <TableHead>Role</TableHead>
                <TableHead>At</TableHead>
                <TableHead className="hidden md:table-cell">Scope</TableHead>
                {isLive("access") && <TableHead className="w-12" />}
              </TableRow>
            </TableHeader>
            <TableBody>
              {rows.map((a, i) => (
                <TableRow key={a.id ?? `${a.principalId}-${a.role}-${i}`}>
                  <TableCell className="py-3 pl-6">
                    <span className="flex items-center gap-2 font-medium">
                      {a.kind === "group" ? <UsersRound className="size-4 text-muted-foreground" /> : <User className="size-4 text-muted-foreground" />}
                      {a.principal}
                    </span>
                  </TableCell>
                  <TableCell>
                    <Badge variant="secondary" className="gap-1">
                      <ShieldCheck className="size-3" />
                      {ROLE_LABELS[a.role]}
                    </Badge>
                  </TableCell>
                  <TableCell className="text-sm">{tenantById(a.tenantId)?.name}</TableCell>
                  <TableCell className="hidden text-sm text-muted-foreground md:table-cell">
                    {a.collections?.length ? a.collections.join(", ") : a.role === "election_manager" ? "All collections" : "Here and in units below"}
                  </TableCell>
                  {isLive("access") && (
                    <TableCell className="pr-4">
                      <RevokeRole assignment={a} />
                    </TableCell>
                  )}
                </TableRow>
              ))}
            </TableBody>
          </Table>
        </Card>
      )}
    </div>
  )
}

function RevokeRole({ assignment: a }: { assignment: AssignmentRow }) {
  const { user } = useAdminContext()
  const label = `${ROLE_LABELS[a.role]} from ${a.principal}`
  const revoke = useAdminMutation((id: string) => adminApi.revokeRole(id), `Removed ${label}`)
  // Removing one's own admin role would lock this page for good.
  const own = a.principalId === user.id && a.role === "tenant_admin"
  return (
    <Button variant="ghost" size="icon-sm" aria-label={`Remove ${label}`} disabled={!a.id || own || revoke.isPending} onClick={() => a.id && revoke.mutate(a.id)}>
      <Trash2 />
    </Button>
  )
}

function AssignRole() {
  const { org, user } = useAdminContext()
  const users = useDirectory()
  const groups = useGroups()
  const collections = useCollections()
  const [open, setOpen] = useState(false)
  const [kind, setKind] = useState<"user" | "group">("group")
  const [principalId, setPrincipalId] = useState("")
  const [role, setRole] = useState<Role>("voter")
  const [tenantId, setTenantId] = useState(org.id)
  const [collectionId, setCollectionId] = useState(ALL)
  const choices = (collections.data ?? []).filter((c) => c.tenantId === tenantId)
  const limit = role === "election_manager" && choices.some((c) => c.id === collectionId) ? collectionId : undefined
  const assign = useAdminMutation(() => adminApi.assignRole(user.id, { kind, principalId, role, tenantId, collectionId: limit }), "Role assigned")
  const principals = kind === "user" ? (users.data ?? []).map((u) => ({ id: u.id, name: u.name })) : (groups.data ?? []).map((g) => ({ id: g.id, name: g.name }))

  return (
    <Dialog open={open} onOpenChange={setOpen}>
      <DialogTrigger asChild>
        <Button>
          <Plus /> Assign role
        </Button>
      </DialogTrigger>
      <DialogContent>
        <DialogHeader>
          <DialogTitle>Assign a role</DialogTitle>
          <DialogDescription>An administrative role alone never grants a vote; voting needs the voter role and the activity's groups.</DialogDescription>
        </DialogHeader>
        <div className="grid gap-4">
          <ToggleGroup
            type="single"
            value={kind}
            onValueChange={(v) => {
              if (v) {
                setKind(v as typeof kind)
                setPrincipalId("")
              }
            }}
            variant="outline"
            className="w-full"
          >
            <ToggleGroupItem value="group" className="flex-1">
              <UsersRound /> Group
            </ToggleGroupItem>
            <ToggleGroupItem value="user" className="flex-1">
              <User /> User
            </ToggleGroupItem>
          </ToggleGroup>
          <div className="grid gap-2">
            <Label>{kind === "user" ? "User" : "Group"}</Label>
            <Select value={principalId} onValueChange={setPrincipalId}>
              <SelectTrigger className="w-full">
                <SelectValue placeholder={`Choose a ${kind}`} />
              </SelectTrigger>
              <SelectContent>
                {principals.map((p) => (
                  <SelectItem key={p.id} value={p.id}>
                    {p.name}
                  </SelectItem>
                ))}
              </SelectContent>
            </Select>
          </div>
          <div className="grid gap-4 sm:grid-cols-2">
            <div className="grid gap-2">
              <Label>Role</Label>
              <Select value={role} onValueChange={(v) => setRole(v as Role)}>
                <SelectTrigger className="w-full">
                  <SelectValue />
                </SelectTrigger>
                <SelectContent>
                  {TENANT_ROLES.map((r) => (
                    <SelectItem key={r} value={r}>
                      {ROLE_LABELS[r]}
                    </SelectItem>
                  ))}
                </SelectContent>
              </Select>
            </div>
            <div className="grid gap-2">
              <Label>At</Label>
              <Select value={tenantId} onValueChange={setTenantId}>
                <SelectTrigger className="w-full">
                  <SelectValue />
                </SelectTrigger>
                <SelectContent>
                  {tenants
                    .filter((t) => subtree(org.id).includes(t.id))
                    .map((t) => (
                      <SelectItem key={t.id} value={t.id}>
                        {t.name}
                      </SelectItem>
                    ))}
                </SelectContent>
              </Select>
            </div>
          </div>
          {role === "election_manager" && choices.length > 0 && (
            <div className="grid gap-2">
              <Label>Activities</Label>
              <Select value={limit ?? ALL} onValueChange={setCollectionId}>
                <SelectTrigger className="w-full" aria-label="Activities">
                  <SelectValue />
                </SelectTrigger>
                <SelectContent>
                  <SelectItem value={ALL}>All collections</SelectItem>
                  {choices.map((c) => (
                    <SelectItem key={c.id} value={c.id}>
                      {c.name}
                    </SelectItem>
                  ))}
                </SelectContent>
              </Select>
            </div>
          )}
        </div>
        <DialogFooter>
          <Button disabled={!principalId || assign.isPending} onClick={() => assign.mutate(undefined, { onSuccess: () => setOpen(false) })}>
            Assign
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  )
}
