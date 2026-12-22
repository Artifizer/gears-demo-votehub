import { zodResolver } from "@hookform/resolvers/zod"
import { MailPlus, MoreHorizontal, Search, UserCheck, UserX } from "lucide-react"
import { useState } from "react"
import { Controller, useForm } from "react-hook-form"
import { z } from "zod"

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
  AlertDialogTrigger,
} from "@/components/ui/alert-dialog"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import { Card } from "@/components/ui/card"
import { Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle, DialogTrigger } from "@/components/ui/dialog"
import { DropdownMenu, DropdownMenuContent, DropdownMenuItem, DropdownMenuTrigger } from "@/components/ui/dropdown-menu"
import { Input } from "@/components/ui/input"
import { Label } from "@/components/ui/label"
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select"
import { Skeleton } from "@/components/ui/skeleton"
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from "@/components/ui/table"
import { relativeTime } from "@/lib/format"
import { ROLE_LABELS } from "@/lib/session"
import { cn } from "@/lib/utils"
import { adminApi } from "@/api/admin"
import { isLive } from "@/api/mode"
import { subtree } from "@/mocks/admin-api"
import type { DirectoryUser } from "@/mocks/admin-data"
import { tenantById } from "@/mocks/api"
import { tenants } from "@/mocks/data"
import type { Role } from "@/mocks/types"

import { PersonChip, useAdminContext, useAdminMutation } from "../common"
import { useDirectory } from "../queries"
import { ImportFromGitHub } from "./github-import"

/** Account Management has no status or last sign-in of a user, and removes instead of disabling. */
const LIVE = isLive("account-management")

const STATUS_STYLE: Record<DirectoryUser["status"], string> = {
  active: "bg-success/12 text-success-strong",
  invited: "bg-chart-5/12 text-info-strong",
  disabled: "bg-muted text-muted-foreground",
}

export function UsersPage() {
  const directory = useDirectory()
  const [q, setQ] = useState("")
  const [role, setRole] = useState<"all" | Role>("all")
  const rows = (directory.data ?? [])
    .filter((u) => role === "all" || u.roles.includes(role))
    .filter((u) => `${u.name} ${u.email}`.toLowerCase().includes(q.toLowerCase()))

  return (
    <div className="space-y-6">
      <PageHeader
        title="Users"
        description="People in your organization and its units. Invitations send a set-password email from the identity provider."
        mock={!LIVE}
        actions={
          <>
            <ImportFromGitHub />
            <InviteUser />
          </>
        }
      />
      <div className="flex flex-col gap-2 sm:flex-row">
        <div className="relative flex-1 sm:max-w-72">
          <Search className="absolute top-1/2 left-2.5 size-4 -translate-y-1/2 text-muted-foreground" />
          <Input className="pl-8" placeholder="Search by name or email" value={q} onChange={(e) => setQ(e.target.value)} aria-label="Search users" />
        </div>
        <Select value={role} onValueChange={(v) => setRole(v as typeof role)}>
          <SelectTrigger className="w-44" aria-label="Role">
            <SelectValue />
          </SelectTrigger>
          <SelectContent>
            <SelectItem value="all">All roles</SelectItem>
            {(["voter", "election_manager", "tenant_admin", "observer", "auditor"] as Role[]).map((r) => (
              <SelectItem key={r} value={r}>
                {ROLE_LABELS[r]}
              </SelectItem>
            ))}
          </SelectContent>
        </Select>
        <p className="tabular self-center text-sm text-muted-foreground sm:ml-auto">{rows.length} users</p>
      </div>
      {directory.isPending ? (
        <Skeleton className="h-96 rounded-xl" />
      ) : (
        <Card className="overflow-hidden py-0">
          <Table>
            <TableHeader className="bg-muted/40">
              <TableRow>
                <TableHead className="pl-6">User</TableHead>
                <TableHead className="hidden md:table-cell">Organization</TableHead>
                <TableHead>Roles</TableHead>
                {!LIVE && <TableHead className="hidden sm:table-cell">Status</TableHead>}
                {!LIVE && <TableHead className="hidden xl:table-cell">Last sign-in</TableHead>}
                <TableHead className="w-12" />
              </TableRow>
            </TableHeader>
            <TableBody>
              {rows.map((u) => (
                <TableRow key={u.id} className={cn(u.status === "disabled" && "opacity-60")}>
                  <TableCell className="py-2.5 pl-6">
                    <PersonChip name={u.name} sub={u.email} />
                  </TableCell>
                  <TableCell className="hidden text-sm md:table-cell">{tenantById(u.tenantId)?.name}</TableCell>
                  <TableCell>
                    <div className="flex flex-wrap gap-1">
                      {u.roles.map((r) => (
                        <Badge key={r} variant={r === "voter" ? "outline" : "secondary"} className="font-normal">
                          {ROLE_LABELS[r]}
                        </Badge>
                      ))}
                    </div>
                  </TableCell>
                  {!LIVE && (
                    <TableCell className="hidden sm:table-cell">
                      <Badge variant="secondary" className={cn("capitalize", STATUS_STYLE[u.status])}>
                        {u.status}
                      </Badge>
                    </TableCell>
                  )}
                  {!LIVE && (
                    <TableCell className="hidden text-sm text-muted-foreground xl:table-cell">{u.lastSignIn ? relativeTime(u.lastSignIn) : "—"}</TableCell>
                  )}
                  <TableCell className="pr-4">
                    {LIVE ? <RemoveUser user={u} /> : <UserMenu user={u} />}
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

function RemoveUser({ user: u }: { user: DirectoryUser }) {
  const { user } = useAdminContext()
  const remove = useAdminMutation(() => adminApi.removeUser(user.id, u.id), `${u.name} removed`)
  return (
    <AlertDialog>
      <AlertDialogTrigger asChild>
        <Button variant="ghost" size="icon-sm" aria-label={`Remove ${u.name}`} disabled={u.id === user.id || remove.isPending}>
          <UserX />
        </Button>
      </AlertDialogTrigger>
      <AlertDialogContent>
        <AlertDialogHeader>
          <AlertDialogTitle>Remove {u.name}?</AlertDialogTitle>
          <AlertDialogDescription>
            This deletes the account {u.email}, its group memberships and roles. They can no longer sign in. This cannot be undone.
          </AlertDialogDescription>
        </AlertDialogHeader>
        <AlertDialogFooter>
          <AlertDialogCancel>Cancel</AlertDialogCancel>
          <AlertDialogAction onClick={() => remove.mutate(undefined)}>Remove user</AlertDialogAction>
        </AlertDialogFooter>
      </AlertDialogContent>
    </AlertDialog>
  )
}

function UserMenu({ user: u }: { user: DirectoryUser }) {
  const { user } = useAdminContext()
  const set = useAdminMutation(
    (status: DirectoryUser["status"]) => adminApi.setUserStatus(user.id, u.id, status),
    u.status === "disabled" ? `${u.name} enabled` : `${u.name} disabled`,
  )
  return (
    <DropdownMenu>
      <DropdownMenuTrigger asChild>
        <Button variant="ghost" size="icon-sm" aria-label={`Actions for ${u.name}`}>
          <MoreHorizontal />
        </Button>
      </DropdownMenuTrigger>
      <DropdownMenuContent align="end">
        {u.status === "disabled" ? (
          <DropdownMenuItem onSelect={() => set.mutate("active")}>
            <UserCheck /> Enable
          </DropdownMenuItem>
        ) : (
          <DropdownMenuItem variant="destructive" disabled={u.id === user.id} onSelect={() => set.mutate("disabled")}>
            <UserX /> Disable
          </DropdownMenuItem>
        )}
      </DropdownMenuContent>
    </DropdownMenu>
  )
}

const inviteSchema = z.object({
  name: z.string().trim().regex(/\S+\s+\S+/, "Enter a first and last name"),
  email: z.email("Enter a valid email"),
  tenantId: z.string(),
  role: z.enum(["voter", "election_manager", "tenant_admin", "observer", "auditor"]),
})

function InviteUser() {
  const { org, user } = useAdminContext()
  const [open, setOpen] = useState(false)
  const form = useForm<z.infer<typeof inviteSchema>>({
    resolver: zodResolver(inviteSchema),
    defaultValues: { name: "", email: "", tenantId: org.id, role: "voter" },
  })
  const invite = useAdminMutation((v: z.infer<typeof inviteSchema>) => adminApi.invite(user.id, v), (_r) => `Invitation sent to ${form.getValues("email")}`)
  const errs = form.formState.errors
  return (
    <Dialog
      open={open}
      onOpenChange={(o) => {
        setOpen(o)
        if (!o) form.reset()
      }}
    >
      <DialogTrigger asChild>
        <Button>
          <MailPlus /> Invite user
        </Button>
      </DialogTrigger>
      <DialogContent>
        <DialogHeader>
          <DialogTitle>Invite a user</DialogTitle>
          <DialogDescription>They get an email with a link to set a password.</DialogDescription>
        </DialogHeader>
        <form id="invite" className="grid gap-4" onSubmit={form.handleSubmit((v) => invite.mutate(v, { onSuccess: () => setOpen(false) }))}>
          <div className="grid gap-2">
            <Label htmlFor="i-name">Full name</Label>
            <Input id="i-name" {...form.register("name")} />
            {errs.name && <p className="text-sm text-destructive">{errs.name.message}</p>}
          </div>
          <div className="grid gap-2">
            <Label htmlFor="i-email">Email</Label>
            <Input id="i-email" type="email" {...form.register("email")} />
            {errs.email && <p className="text-sm text-destructive">{errs.email.message}</p>}
          </div>
          <div className="grid gap-4 sm:grid-cols-2">
            <div className="grid gap-2">
              <Label>Organization</Label>
              <Controller
                control={form.control}
                name="tenantId"
                render={({ field }) => (
                  <Select value={field.value} onValueChange={field.onChange}>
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
                )}
              />
            </div>
            <div className="grid gap-2">
              <Label>Role</Label>
              <Controller
                control={form.control}
                name="role"
                render={({ field }) => (
                  <Select value={field.value} onValueChange={field.onChange}>
                    <SelectTrigger className="w-full">
                      <SelectValue />
                    </SelectTrigger>
                    <SelectContent>
                      {(["voter", "election_manager", "observer", "auditor", "tenant_admin"] as Role[]).map((r) => (
                        <SelectItem key={r} value={r}>
                          {ROLE_LABELS[r]}
                        </SelectItem>
                      ))}
                    </SelectContent>
                  </Select>
                )}
              />
            </div>
          </div>
        </form>
        <DialogFooter>
          <Button type="submit" form="invite" disabled={invite.isPending}>
            Send invitation
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  )
}
