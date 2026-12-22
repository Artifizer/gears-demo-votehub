import { useQuery } from "@tanstack/react-query"
import { KeyRound, Loader2, Plus, Send, Trash2, Webhook as WebhookIcon } from "lucide-react"
import { useState } from "react"
import { Link } from "react-router"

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
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card"
import { Checkbox } from "@/components/ui/checkbox"
import { Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle, DialogTrigger } from "@/components/ui/dialog"
import { Input } from "@/components/ui/input"
import { Label } from "@/components/ui/label"
import { Skeleton } from "@/components/ui/skeleton"
import { Switch } from "@/components/ui/switch"
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from "@/components/ui/table"
import { dateTime, relativeTime } from "@/lib/format"
import { cn } from "@/lib/utils"
import { adminApi } from "@/api/admin"
import { isLive, isMock } from "@/api/mode"
import { accountOf } from "@/api/directory"
import { SECRET_LENGTH } from "@/api/rules"
import type { Delivery, Webhook, WebhookEvent } from "@/api/types"

import { useAdminContext, useAdminMutation } from "../common"

const EVENTS: WebhookEvent[] = ["election.opened", "election.closed", "results.released"]

/** While the page is open: a delivery can take a while, and its retries do. */
const REFRESH = isLive("notifications") ? 5_000 : false

/** Webhooks (PRD §9, VH-TA-011): signed deliveries with secrets from CredStore. */
export function WebhooksPage() {
  const { org, isAdmin } = useAdminContext()
  const hooks = useQuery({ queryKey: ["admin", "webhooks", org.id], queryFn: () => adminApi.webhooks(org.id) })
  const history = useQuery({ queryKey: ["admin", "deliveries", org.id], queryFn: () => adminApi.deliveries(org.id), refetchInterval: REFRESH })
  const elections = useQuery({ queryKey: ["admin", "elections", org.id, ""], queryFn: () => adminApi.elections(org.id, "") })
  const name = (d: Delivery) => d.webhook ?? hooks.data?.find((h) => h.id === d.webhookId)?.name ?? d.webhookId
  const title = (d: Delivery) => elections.data?.find((e) => e.id === d.electionId)?.title

  return (
    <div className="space-y-8">
      <PageHeader
        title="Webhooks"
        description="Send voting events to your systems. Secrets are stored in CredStore and never shown again."
        mock={isMock("notifications")}
        actions={isAdmin && <NewWebhook />}
      />
      {hooks.isPending ? (
        <Skeleton className="h-48 rounded-xl" />
      ) : (
        <div className="grid gap-4 md:grid-cols-2">
          {hooks.data?.map((w) => <WebhookCard key={w.id} webhook={w} canEdit={isAdmin} />)}
          {isAdmin && hooks.data?.length === 0 && <p className="text-sm text-muted-foreground">No webhook yet.</p>}
        </div>
      )}

      <Card className="overflow-hidden pb-0">
        <CardHeader>
          <CardTitle className="text-base">Delivery history</CardTitle>
          <CardDescription>Retried with backoff until the endpoint answers 2xx</CardDescription>
        </CardHeader>
        <Table>
          <TableHeader className="bg-muted/40">
            <TableRow>
              <TableHead className="pl-6">Event</TableHead>
              <TableHead className="hidden sm:table-cell">Endpoint</TableHead>
              <TableHead>Status</TableHead>
              <TableHead className="hidden md:table-cell">Attempts</TableHead>
              <TableHead className="pr-6 text-right">When</TableHead>
            </TableRow>
          </TableHeader>
          <TableBody>
            {history.data?.map((d) => (
              <TableRow key={d.id}>
                <TableCell className="py-2.5 pl-6">
                  <p className="font-mono text-xs">{d.event}</p>
                  <p className="text-xs text-muted-foreground">
                    {d.electionId === "test" ? "Test delivery" : <Link to={`/admin/elections/${d.electionId}`} className="hover:underline">{title(d)}</Link>}
                  </p>
                </TableCell>
                <TableCell className="hidden text-sm sm:table-cell">{name(d)}</TableCell>
                <TableCell>
                  <Badge
                    variant="secondary"
                    className={cn(
                      "font-mono",
                      d.outcome === "delivered" && "bg-success/12 text-success-strong",
                      d.outcome === "failed" && "bg-destructive/10 text-destructive",
                    )}
                  >
                    {d.status}
                  </Badge>
                  {d.durationMs !== undefined && <span className="ml-2 text-xs text-muted-foreground">{d.durationMs} ms</span>}
                  {d.outcome === "pending" && d.attempts > 0 && <span className="ml-2 text-xs text-muted-foreground">tried again soon</span>}
                </TableCell>
                <TableCell className="tabular hidden text-sm md:table-cell">{d.attempts}</TableCell>
                <TableCell className="pr-6 text-right text-sm text-muted-foreground" title={dateTime(d.at)}>
                  {relativeTime(d.at)}
                </TableCell>
              </TableRow>
            ))}
          </TableBody>
        </Table>
      </Card>
    </div>
  )
}

function WebhookCard({ webhook: w, canEdit }: { webhook: Webhook; canEdit: boolean }) {
  const toggle = useAdminMutation((enabled: boolean) => adminApi.setWebhookEnabled(w.id, enabled), (_r) => `${w.name} updated`)
  const test = useAdminMutation(() => adminApi.testWebhook(w.id), (d) =>
    d.outcome === "delivered" ? `Test delivered to ${w.name}` : `${w.name} did not take the test: ${d.status}`,
  )
  return (
    <Card>
      <CardHeader className="flex flex-row items-start justify-between gap-3">
        <div className="flex gap-3">
          <span className="flex size-9 items-center justify-center rounded-lg bg-primary/10 text-primary">
            <WebhookIcon className="size-4" />
          </span>
          <div className="min-w-0 space-y-1">
            <CardTitle className="text-base">{w.name}</CardTitle>
            <CardDescription className="truncate font-mono text-xs">{w.url}</CardDescription>
          </div>
        </div>
        <Switch checked={w.enabled} disabled={!canEdit} onCheckedChange={(c) => toggle.mutate(c)} aria-label={`Enable ${w.name}`} />
      </CardHeader>
      <CardContent className="space-y-3">
        <div className="flex flex-wrap gap-1">
          {w.events.map((e) => (
            <Badge key={e} variant="outline" className="font-mono text-[11px] font-normal">
              {e}
            </Badge>
          ))}
        </div>
        <div className="flex items-center justify-between gap-3 rounded-lg border bg-muted/30 px-3 py-2">
          <span className="flex min-w-0 items-center gap-2 text-xs">
            <KeyRound className="size-3.5 shrink-0 text-muted-foreground" />
            <span className="text-muted-foreground">Signing secret</span>
            <span className="font-mono tracking-widest">••••••••</span>
          </span>
          {canEdit && (
            <RotateSecret webhook={w} />
          )}
        </div>
        {canEdit && (
          <div className="flex items-center justify-between gap-2">
            <Button variant="outline" size="sm" onClick={() => test.mutate(undefined)} disabled={test.isPending}>
              {test.isPending ? <Loader2 className="animate-spin" /> : <Send />}
              Send test delivery
            </Button>
            <RemoveWebhook webhook={w} />
          </div>
        )}
      </CardContent>
    </Card>
  )
}

const tooShort = (secret: string) => secret.length < SECRET_LENGTH

function SecretField({ id, value, onChange }: { id: string; value: string; onChange: (secret: string) => void }) {
  return (
    <div className="grid gap-2">
      <Label htmlFor={id}>Signing secret</Label>
      <Input id={id} type="password" autoComplete="off" value={value} onChange={(e) => onChange(e.target.value)} />
      <p className="text-xs text-muted-foreground">At least {SECRET_LENGTH} characters; your endpoint checks the signature with it.</p>
    </div>
  )
}

function RotateSecret({ webhook: w }: { webhook: Webhook }) {
  const [open, setOpen] = useState(false)
  const [secret, setSecret] = useState("")
  const rotate = useAdminMutation(() => adminApi.rotateWebhook(w.id, secret), `${w.name} signs with the new secret from now on`)
  const change = (next: boolean) => {
    setOpen(next)
    setSecret("")
  }
  return (
    <Dialog open={open} onOpenChange={change}>
      <DialogTrigger asChild>
        <Button variant="ghost" size="xs" aria-label={`Rotate the secret of ${w.name}`}>
          Rotate
        </Button>
      </DialogTrigger>
      <DialogContent>
        <DialogHeader>
          <DialogTitle>Rotate the secret of {w.name}</DialogTitle>
          <DialogDescription>The next delivery is signed with the new secret. The old one is gone.</DialogDescription>
        </DialogHeader>
        <SecretField id={`rotate-${w.id}`} value={secret} onChange={setSecret} />
        <DialogFooter>
          <Button disabled={tooShort(secret) || rotate.isPending} onClick={() => rotate.mutate(undefined, { onSuccess: () => change(false) })}>
            Rotate secret
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  )
}

function RemoveWebhook({ webhook: w }: { webhook: Webhook }) {
  const remove = useAdminMutation(() => adminApi.removeWebhook(w.id), `${w.name} deleted`)
  return (
    <AlertDialog>
      <AlertDialogTrigger asChild>
        <Button variant="ghost" size="icon-sm" aria-label={`Delete ${w.name}`}>
          <Trash2 />
        </Button>
      </AlertDialogTrigger>
      <AlertDialogContent>
        <AlertDialogHeader>
          <AlertDialogTitle>Delete {w.name}?</AlertDialogTitle>
          <AlertDialogDescription>Nothing more is sent to it and its secret is deleted. The delivery history stays.</AlertDialogDescription>
        </AlertDialogHeader>
        <AlertDialogFooter>
          <AlertDialogCancel>Cancel</AlertDialogCancel>
          <AlertDialogAction onClick={() => remove.mutate(undefined)}>Delete webhook</AlertDialogAction>
        </AlertDialogFooter>
      </AlertDialogContent>
    </AlertDialog>
  )
}

function NewWebhook() {
  const { org, user } = useAdminContext()
  const [open, setOpen] = useState(false)
  const [name, setName] = useState("")
  const [url, setUrl] = useState("https://")
  const [secret, setSecret] = useState("")
  const [events, setEvents] = useState<WebhookEvent[]>(["results.released"])
  // The server decides which hosts it calls; plain HTTP is for those its operator trusts.
  const validUrl = (isLive("notifications") ? /^https?:\/\/[^\s/]+/ : /^https:\/\/[^\s/]+\.[^\s]+/).test(url)
  const create = useAdminMutation(
    () => adminApi.createWebhook(user.id, { name, url, events, secret, tenantId: accountOf(org.id)?.id ?? org.id }),
    "Webhook added; the secret is stored in CredStore",
  )
  return (
    <Dialog open={open} onOpenChange={setOpen}>
      <DialogTrigger asChild>
        <Button>
          <Plus /> Add webhook
        </Button>
      </DialogTrigger>
      <DialogContent>
        <DialogHeader>
          <DialogTitle>Add a webhook</DialogTitle>
          <DialogDescription>VoteHub signs each delivery with the secret; it is kept in CredStore and cannot be read back.</DialogDescription>
        </DialogHeader>
        <div className="grid gap-4">
          <div className="grid gap-2">
            <Label htmlFor="w-name">Name</Label>
            <Input id="w-name" value={name} onChange={(e) => setName(e.target.value)} />
          </div>
          <div className="grid gap-2">
            <Label htmlFor="w-url">Endpoint URL</Label>
            <Input id="w-url" value={url} onChange={(e) => setUrl(e.target.value)} className="font-mono text-sm" aria-invalid={url.length > 8 && !validUrl} />
            {url.length > 8 && !validUrl && <p className="text-sm text-destructive">Use an https:// URL</p>}
          </div>
          <SecretField id="w-secret" value={secret} onChange={setSecret} />
          <fieldset className="grid gap-2">
            <legend className="mb-2 text-sm font-medium">Events</legend>
            {EVENTS.map((e) => (
              <label key={e} className="flex items-center gap-2 text-sm">
                <Checkbox checked={events.includes(e)} onCheckedChange={(c) => setEvents(c ? [...events, e] : events.filter((x) => x !== e))} />
                <span className="font-mono text-xs">{e}</span>
              </label>
            ))}
          </fieldset>
        </div>
        <DialogFooter>
          <Button
            disabled={!name || !validUrl || tooShort(secret) || events.length === 0 || create.isPending}
            onClick={() => create.mutate(undefined, { onSuccess: () => { setOpen(false); setName(""); setUrl("https://"); setSecret("") } })}
          >
            Add webhook
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  )
}
