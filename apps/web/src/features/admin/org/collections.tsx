import { FolderKanban, Pencil, Plus, Trash2, User, UserPlus, UsersRound, X } from "lucide-react"
import { useState } from "react"

import { adminApi } from "@/api/admin"
import { isMock } from "@/api/mode"
import { PageHeader } from "@/components/common/page-header"
import { Button } from "@/components/ui/button"
import { Card, CardContent, CardDescription, CardFooter, CardHeader, CardTitle } from "@/components/ui/card"
import { Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle, DialogTrigger } from "@/components/ui/dialog"
import { Input } from "@/components/ui/input"
import { Label } from "@/components/ui/label"
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select"
import { Skeleton } from "@/components/ui/skeleton"
import { accountOf } from "@/api/directory"
import type { CollectionRow } from "@/api/types"

import { PersonChip, useAdminContext, useAdminMutation } from "../common"
import { useCollections, useDirectory, useGroups } from "../queries"

/** Election collections (PRD §4.7, VH-TA-009): resource groups that scope election managers. */
export function CollectionsPage() {
  const collections = useCollections()
  return (
    <div className="space-y-6">
      <PageHeader
        title="Collections"
        description="Group activities and decide who manages them. A manager assigned to a collection sees and runs only the activities in it."
        mock={isMock("elections")}
        actions={<NameDialog />}
      />
      {collections.isPending ? (
        <Skeleton className="h-48 rounded-xl" />
      ) : collections.isError ? (
        <p className="text-sm text-destructive">{collections.error.message}</p>
      ) : collections.data.length === 0 ? (
        <p className="text-sm text-muted-foreground">No collections yet. An activity that names none goes to General, which is created with it.</p>
      ) : (
        <div className="grid gap-4 md:grid-cols-2">
          {collections.data.map((c) => (
            <CollectionCard key={c.id} collection={c} />
          ))}
        </div>
      )}
    </div>
  )
}

function CollectionCard({ collection: c }: { collection: CollectionRow }) {
  const remove = useAdminMutation(() => adminApi.removeCollection(c.id), `Deleted ${c.name}`)
  const revoke = useAdminMutation((id: string) => adminApi.revokeRole(id), "Manager removed")
  return (
    <Card>
      <CardHeader className="flex flex-row items-start gap-3">
        <span className="flex size-9 items-center justify-center rounded-lg bg-primary/10 text-primary">
          <FolderKanban className="size-4" />
        </span>
        <div className="flex-1 space-y-1">
          <CardTitle className="text-base">{c.name}</CardTitle>
          <CardDescription className="tabular">
            {c.electionCount} {c.electionCount === 1 ? "activity" : "activities"}
          </CardDescription>
        </div>
        <NameDialog collection={c} />
        <Button
          variant="ghost"
          size="icon-sm"
          aria-label={`Delete ${c.name}`}
          title={c.electionCount ? "Only an empty collection can be deleted" : undefined}
          disabled={c.electionCount > 0 || remove.isPending}
          onClick={() => remove.mutate(undefined)}
        >
          <Trash2 />
        </Button>
      </CardHeader>
      <CardContent className="space-y-3">
        <p className="text-xs font-medium text-muted-foreground">Managers of this collection</p>
        {c.managers.length === 0 && <p className="text-sm text-muted-foreground">Only administrators and managers of all collections</p>}
        {c.managers.map((m) => (
          <div key={m.assignmentId ?? m.id} className="flex items-center justify-between gap-2">
            <PersonChip name={m.name} sub={m.kind === "group" ? "Group" : "Voting manager"} />
            {m.assignmentId && (
              <Button
                variant="ghost"
                size="icon-sm"
                aria-label={`Remove ${m.name} from ${c.name}`}
                disabled={revoke.isPending}
                onClick={() => m.assignmentId && revoke.mutate(m.assignmentId)}
              >
                <X />
              </Button>
            )}
          </div>
        ))}
      </CardContent>
      <CardFooter className="border-t">
        <AssignManager collection={c} />
      </CardFooter>
    </Card>
  )
}

function AssignManager({ collection: c }: { collection: CollectionRow }) {
  const { user } = useAdminContext()
  const users = useDirectory()
  const groups = useGroups()
  const [open, setOpen] = useState(false)
  const [chosen, setChosen] = useState("")
  const assign = useAdminMutation(() => {
    const [kind, principalId] = chosen.split(" ") as ["user" | "group", string]
    return adminApi.assignRole(user.id, { kind, principalId, role: "election_manager", tenantId: c.tenantId, collectionId: c.id })
  }, "Manager assigned")
  const known = new Set(c.managers.map((m) => m.id))
  return (
    <Dialog
      open={open}
      onOpenChange={(now) => {
        setOpen(now)
        setChosen("")
      }}
    >
      <DialogTrigger asChild>
        <Button variant="ghost" size="sm" aria-label={`Assign a manager to ${c.name}`}>
          <UserPlus /> Assign manager
        </Button>
      </DialogTrigger>
      <DialogContent>
        <DialogHeader>
          <DialogTitle>Assign a manager to {c.name}</DialogTitle>
          <DialogDescription>They get the voting manager role for the activities of this collection only.</DialogDescription>
        </DialogHeader>
        <div className="grid gap-2">
          <Label>User or group</Label>
          <Select value={chosen} onValueChange={setChosen}>
            <SelectTrigger className="w-full" aria-label="User or group">
              <SelectValue placeholder="Choose a user or a group" />
            </SelectTrigger>
            <SelectContent>
              {(groups.data ?? [])
                .filter((g) => !known.has(g.id))
                .map((g) => (
                  <SelectItem key={g.id} value={`group ${g.id}`}>
                    <UsersRound /> {g.name}
                  </SelectItem>
                ))}
              {(users.data ?? [])
                .filter((u) => !known.has(u.id))
                .map((u) => (
                  <SelectItem key={u.id} value={`user ${u.id}`}>
                    <User /> {u.name}
                  </SelectItem>
                ))}
            </SelectContent>
          </Select>
        </div>
        <DialogFooter>
          <Button disabled={!chosen || assign.isPending} onClick={() => assign.mutate(undefined, { onSuccess: () => setOpen(false) })}>
            Assign
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  )
}

/** Creates a collection, or renames the given one. */
function NameDialog({ collection: c }: { collection?: CollectionRow }) {
  const { org, user } = useAdminContext()
  const [open, setOpen] = useState(false)
  const [name, setName] = useState("")
  const save = useAdminMutation(
    () =>
      c ? adminApi.renameCollection(c.id, name) : adminApi.createCollection(user.id, { name, tenantId: accountOf(org.id)?.id ?? org.id }),
    c ? "Collection renamed" : "Collection created",
  )
  return (
    <Dialog
      open={open}
      onOpenChange={(now) => {
        setOpen(now)
        setName(c?.name ?? "")
      }}
    >
      <DialogTrigger asChild>
        {c ? (
          <Button variant="ghost" size="icon-sm" aria-label={`Rename ${c.name}`}>
            <Pencil />
          </Button>
        ) : (
          <Button>
            <Plus /> New collection
          </Button>
        )}
      </DialogTrigger>
      <DialogContent>
        <DialogHeader>
          <DialogTitle>{c ? `Rename ${c.name}` : "New collection"}</DialogTitle>
          <DialogDescription>An activity is put in a collection when it is created and stays there.</DialogDescription>
        </DialogHeader>
        <div className="grid gap-2">
          <Label htmlFor="c-name">Name</Label>
          <Input id="c-name" value={name} maxLength={255} onChange={(e) => setName(e.target.value)} />
        </div>
        <DialogFooter>
          <Button disabled={name.trim().length < 2 || save.isPending} onClick={() => save.mutate(undefined, { onSuccess: () => setOpen(false) })}>
            {c ? "Rename" : "Create"}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  )
}
