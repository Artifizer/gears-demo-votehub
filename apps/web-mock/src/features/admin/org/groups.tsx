import { useQuery } from "@tanstack/react-query"
import { ChevronRight, Plus, ShieldCheck, UsersRound, X } from "lucide-react"
import { useState } from "react"

import { EmptyState, PageHeader } from "@/components/common/page-header"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card"
import { Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle, DialogTrigger } from "@/components/ui/dialog"
import { Input } from "@/components/ui/input"
import { Label } from "@/components/ui/label"
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select"
import { Skeleton } from "@/components/ui/skeleton"
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs"
import { number } from "@/lib/format"
import { ROLE_LABELS } from "@/lib/session"
import { cn } from "@/lib/utils"
import { adminApi } from "@/api/admin"
import { isMock } from "@/api/mode"
import { subtree, type GroupMember } from "@/mocks/admin-api"
import { tenantById } from "@/mocks/api"
import { tenants } from "@/mocks/data"
import type { Group } from "@/mocks/types"

import { PersonChip, useAdminContext, useAdminMutation } from "../common"
import { useDirectory, useGroups, useRoleAssignments } from "../queries"

/** User groups in Resource Group (PRD §7, VH-TA-006). */
export function GroupsPage() {
  const groups = useGroups()
  const list = groups.data ?? []
  const [selected, setSelected] = useState<string>()
  const current = list.find((g) => g.id === selected) ?? list[0]

  return (
    <div className="space-y-6">
      <PageHeader title="Groups" description="Activities are sent to groups. Nested groups are included in their parents." mock={isMock("resource-group")} actions={<NewGroup groups={list} />} />
      {groups.isPending ? (
        <Skeleton className="h-96 rounded-xl" />
      ) : (
        <div className="grid gap-6 lg:grid-cols-[300px_1fr]">
          <Card className="py-2">
            <CardContent className="px-2">
              <GroupTree groups={list} selected={current?.id} onSelect={setSelected} />
            </CardContent>
          </Card>
          {current ? <GroupDetail group={current} all={list} onSelect={setSelected} /> : <EmptyState icon={<UsersRound className="size-5" />} title="No groups yet" />}
        </div>
      )}
    </div>
  )
}

function GroupTree({ groups, selected, onSelect }: { groups: Group[]; selected?: string; onSelect: (id: string) => void }) {
  const roots = groups.filter((g) => !g.parentId || !groups.some((x) => x.id === g.parentId))
  const render = (g: Group, depth: number): React.ReactNode => {
    const children = groups.filter((c) => c.parentId === g.id)
    return (
      <li key={g.id}>
        <button
          type="button"
          onClick={() => onSelect(g.id)}
          aria-current={selected === g.id}
          className={cn(
            "flex w-full items-center gap-2 rounded-md px-2 py-1.5 text-left text-sm transition-colors hover:bg-muted",
            selected === g.id && "bg-primary/10 font-medium text-primary hover:bg-primary/10",
          )}
          style={{ paddingLeft: 8 + depth * 18 }}
        >
          {children.length ? <ChevronRight className="size-3.5 rotate-90 text-muted-foreground" /> : <span className="w-3.5" />}
          <UsersRound className="size-4 shrink-0 opacity-70" />
          <span className="flex-1 truncate">{g.name}</span>
          <span className="tabular text-xs text-muted-foreground">{number(g.memberCount)}</span>
        </button>
        {children.length > 0 && <ul>{children.map((c) => render(c, depth + 1))}</ul>}
      </li>
    )
  }
  return <ul className="space-y-0.5">{roots.map((g) => render(g, 0))}</ul>
}

const SHOWN = 12

function AddMember({ group: g, members }: { group: Group; members: GroupMember[] }) {
  const people = useDirectory()
  const add = useAdminMutation((userId: string) => adminApi.addMember(g.id, userId), `Added to ${g.name}`)
  const candidates = (people.data ?? []).filter((u) => !members.some((m) => m.id === u.id && m.direct))
  return (
    <Select value="" disabled={add.isPending || candidates.length === 0} onValueChange={(id) => add.mutate(id)}>
      <SelectTrigger className="mb-2 w-full sm:w-72" aria-label="Add a member">
        <SelectValue placeholder={people.data && candidates.length === 0 ? "Everyone is a member" : "Add a member…"} />
      </SelectTrigger>
      <SelectContent>
        {candidates.map((u) => (
          <SelectItem key={u.id} value={u.id}>
            {u.name} · {u.email}
          </SelectItem>
        ))}
      </SelectContent>
    </Select>
  )
}

function GroupDetail({ group: g, all, onSelect }: { group: Group; all: Group[]; onSelect: (id: string) => void }) {
  const members = useQuery({ queryKey: ["admin", "group-members", g.id], queryFn: () => adminApi.groupMembers(g.id) })
  const remove = useAdminMutation((userId: string) => adminApi.removeMember(g.id, userId), `Removed from ${g.name}`)
  const nested = all.filter((x) => x.parentId === g.id)
  const roles = (useRoleAssignments().data ?? []).filter((r) => r.kind === "group" && r.principalId === g.id)
  const parent = all.find((x) => x.id === g.parentId)
  return (
    <Card>
      <CardHeader>
        <CardDescription>
          {tenantById(g.tenantId)?.name}
          {parent && ` · inside ${parent.name}`}
        </CardDescription>
        <CardTitle className="text-xl">{g.name}</CardTitle>
        <div className="flex gap-4 pt-1 text-sm text-muted-foreground">
          <span>
            <span className="tabular font-semibold text-foreground">{number(g.memberCount)}</span> members
          </span>
          <span>
            <span className="tabular font-semibold text-foreground">{nested.length}</span> nested groups
          </span>
          <span>
            <span className="tabular font-semibold text-foreground">{roles.length}</span> roles
          </span>
        </div>
      </CardHeader>
      <CardContent>
        <Tabs defaultValue="members" key={g.id}>
          <TabsList>
            <TabsTrigger value="members">Members</TabsTrigger>
            <TabsTrigger value="nested">Nested groups</TabsTrigger>
            <TabsTrigger value="roles">Roles</TabsTrigger>
          </TabsList>
          <TabsContent value="members" className="mt-4">
            {members.isPending ? (
              <Skeleton className="h-40" />
            ) : (
              <div className="space-y-1">
                <AddMember group={g} members={members.data ?? []} />
                {members.data?.slice(0, SHOWN).map((u) => (
                  <div key={u.id} className="flex items-center justify-between rounded-lg px-2 py-1.5 hover:bg-muted/50">
                    <PersonChip name={u.name} sub={u.email} />
                    <span className="ml-auto hidden max-w-44 shrink-0 truncate text-right text-xs text-muted-foreground sm:block">{tenantById(u.tenantId)?.name}</span>
                    {u.direct ? (
                      <Button
                        variant="ghost"
                        size="icon-sm"
                        className="ml-2"
                        aria-label={`Remove ${u.name} from ${g.name}`}
                        disabled={remove.isPending}
                        onClick={() => remove.mutate(u.id)}
                      >
                        <X />
                      </Button>
                    ) : (
                      <span className="ml-2 text-xs text-muted-foreground">nested</span>
                    )}
                  </div>
                ))}
                <p className="px-2 pt-2 text-xs text-muted-foreground">
                  Showing {Math.min(SHOWN, members.data?.length ?? 0)} of {number(g.memberCount)} members
                  {isMock("resource-group") && " (demo directory)"}
                </p>
              </div>
            )}
          </TabsContent>
          <TabsContent value="nested" className="mt-4 space-y-2">
            {nested.length === 0 && <p className="text-sm text-muted-foreground">No nested groups.</p>}
            {nested.map((n) => (
              <button key={n.id} type="button" onClick={() => onSelect(n.id)} className="flex w-full items-center justify-between rounded-lg border px-3 py-2 text-left text-sm hover:bg-muted/50">
                <span className="flex items-center gap-2">
                  <UsersRound className="size-4 text-muted-foreground" />
                  {n.name}
                </span>
                <span className="tabular text-xs text-muted-foreground">{number(n.memberCount)} members</span>
              </button>
            ))}
          </TabsContent>
          <TabsContent value="roles" className="mt-4 space-y-2">
            {roles.length === 0 && <p className="text-sm text-muted-foreground">No roles are assigned to this group.</p>}
            {roles.map((r, i) => (
              <div key={i} className="flex items-center justify-between rounded-lg border px-3 py-2 text-sm">
                <span className="flex items-center gap-2">
                  <ShieldCheck className="size-4 text-primary" />
                  {ROLE_LABELS[r.role]}
                </span>
                <Badge variant="outline" className="font-normal">
                  at {tenantById(r.tenantId)?.name}
                </Badge>
              </div>
            ))}
          </TabsContent>
        </Tabs>
      </CardContent>
    </Card>
  )
}

function NewGroup({ groups }: { groups: Group[] }) {
  const { org, user } = useAdminContext()
  const [open, setOpen] = useState(false)
  const [name, setName] = useState("")
  const [tenantId, setTenantId] = useState(org.id)
  const [parentId, setParentId] = useState("none")
  const create = useAdminMutation(
    () => adminApi.createGroup(user.id, { name, tenantId, parentId: parentId === "none" ? undefined : parentId }),
    "Group created",
  )
  return (
    <Dialog open={open} onOpenChange={setOpen}>
      <DialogTrigger asChild>
        <Button>
          <Plus /> New group
        </Button>
      </DialogTrigger>
      <DialogContent>
        <DialogHeader>
          <DialogTitle>New group</DialogTitle>
          <DialogDescription>Groups live in Resource Group; nest a group to include its members in the parent.</DialogDescription>
        </DialogHeader>
        <div className="grid gap-4">
          <div className="grid gap-2">
            <Label htmlFor="g-name">Name</Label>
            <Input id="g-name" value={name} onChange={(e) => setName(e.target.value)} placeholder="e.g. Robotics society" />
          </div>
          <div className="grid gap-4 sm:grid-cols-2">
            <div className="grid gap-2">
              <Label>Organization</Label>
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
            <div className="grid gap-2">
              <Label>Inside group</Label>
              <Select value={parentId} onValueChange={setParentId}>
                <SelectTrigger className="w-full">
                  <SelectValue />
                </SelectTrigger>
                <SelectContent>
                  <SelectItem value="none">None (top level)</SelectItem>
                  {groups.map((g) => (
                    <SelectItem key={g.id} value={g.id}>
                      {g.name}
                    </SelectItem>
                  ))}
                </SelectContent>
              </Select>
            </div>
          </div>
        </div>
        <DialogFooter>
          <Button disabled={name.trim().length < 2 || create.isPending} onClick={() => create.mutate(undefined, { onSuccess: () => { setOpen(false); setName("") } })}>
            Create group
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  )
}
