import { FolderKanban, Plus } from "lucide-react"
import { useState } from "react"

import { PageHeader } from "@/components/common/page-header"
import { Button } from "@/components/ui/button"
import { Card, CardContent, CardDescription, CardFooter, CardHeader, CardTitle } from "@/components/ui/card"
import { Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle, DialogTrigger } from "@/components/ui/dialog"
import { Input } from "@/components/ui/input"
import { Label } from "@/components/ui/label"
import { Skeleton } from "@/components/ui/skeleton"
import { Textarea } from "@/components/ui/textarea"
import { adminApi } from "@/api/admin"
import { accountOf } from "@/mocks/admin-api"

import { PersonChip, personName, useAdminContext, useAdminMutation } from "../common"
import { useCollections } from "../queries"

/** Election collections (PRD §4.7, VH-TA-009): resource groups that scope election managers. */
export function CollectionsPage() {
  const collections = useCollections()
  return (
    <div className="space-y-6">
      <PageHeader
        title="Collections"
        description="Group elections and decide who manages them. Election managers act only on the collections assigned to them."
        mock
        actions={<NewCollection />}
      />
      {collections.isPending ? (
        <Skeleton className="h-48 rounded-xl" />
      ) : (
        <div className="grid gap-4 md:grid-cols-2">
          {collections.data?.map((c) => (
            <Card key={c.id}>
              <CardHeader className="flex flex-row items-start gap-3">
                <span className="flex size-9 items-center justify-center rounded-lg bg-primary/10 text-primary">
                  <FolderKanban className="size-4" />
                </span>
                <div className="space-y-1">
                  <CardTitle className="text-base">{c.name}</CardTitle>
                  <CardDescription>{c.description}</CardDescription>
                </div>
              </CardHeader>
              <CardContent className="space-y-2">
                <p className="text-xs font-medium text-muted-foreground">Managers</p>
                {c.managerIds.length === 0 ? (
                  <p className="text-sm text-muted-foreground">Only tenant admins</p>
                ) : (
                  c.managerIds.map((id) => <PersonChip key={id} name={personName(id)} sub="Election manager" />)
                )}
              </CardContent>
              <CardFooter className="justify-between border-t text-sm text-muted-foreground">
                <span className="tabular">
                  {c.electionCount} election{c.electionCount === 1 ? "" : "s"}
                </span>
                <Button variant="ghost" size="sm">
                  Assign managers
                </Button>
              </CardFooter>
            </Card>
          ))}
        </div>
      )}
    </div>
  )
}

function NewCollection() {
  const { org, user } = useAdminContext()
  const [open, setOpen] = useState(false)
  const [name, setName] = useState("")
  const [description, setDescription] = useState("")
  const create = useAdminMutation(
    () => adminApi.createCollection(user.id, { name, description, tenantId: accountOf(org.id)?.id ?? org.id, managerIds: [] }),
    `Collection created`,
  )
  return (
    <Dialog open={open} onOpenChange={setOpen}>
      <DialogTrigger asChild>
        <Button>
          <Plus /> New collection
        </Button>
      </DialogTrigger>
      <DialogContent>
        <DialogHeader>
          <DialogTitle>New collection</DialogTitle>
          <DialogDescription>A collection is a Resource Group of elections; roles scoped to it apply to every election inside.</DialogDescription>
        </DialogHeader>
        <div className="grid gap-4">
          <div className="grid gap-2">
            <Label htmlFor="c-name">Name</Label>
            <Input id="c-name" value={name} onChange={(e) => setName(e.target.value)} />
          </div>
          <div className="grid gap-2">
            <Label htmlFor="c-desc">Description</Label>
            <Textarea id="c-desc" value={description} onChange={(e) => setDescription(e.target.value)} rows={2} />
          </div>
        </div>
        <DialogFooter>
          <Button
            disabled={name.trim().length < 2 || create.isPending}
            onClick={() =>
              create.mutate(undefined, {
                onSuccess: () => {
                  setOpen(false)
                  setName("")
                  setDescription("")
                },
              })
            }
          >
            Create
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  )
}
