import { useMutation, useQueryClient } from "@tanstack/react-query"
import { ArrowLeft, Check, CircleAlert, Loader2, Search } from "lucide-react"
import { useState } from "react"

import { adminApi } from "@/api/admin"
import { GitHubIcon } from "@/components/brand/social-icons"
import { Alert, AlertDescription } from "@/components/ui/alert"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import { Checkbox } from "@/components/ui/checkbox"
import { Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle, DialogTrigger } from "@/components/ui/dialog"
import { Input } from "@/components/ui/input"
import { Label } from "@/components/ui/label"
import { Progress } from "@/components/ui/progress"
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select"
import { ROLE_LABELS } from "@/lib/session"
import { cn } from "@/lib/utils"
import { subtree, type GithubImport, type GithubInvitationResult, type GithubMember } from "@/mocks/admin-api"
import { tenants } from "@/mocks/data"
import type { Role } from "@/mocks/types"

import { useAdminContext } from "../common"

const TOKEN_PAGE = "https://github.com/settings/tokens/new?scopes=read:org,read:user,user:email&description=VoteHub%20import"
/** People per request: each one takes the identity provider several calls and an email. */
const CHUNK = 10
const ROLES: Role[] = ["voter", "election_manager", "observer", "auditor", "tenant_admin"]

/** What the administrator chose and corrected for one member. */
type Person = { login: string; firstName: string; lastName: string; email: string; selected: boolean; member: boolean }

const isEmail = (text: string) => /^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(text.trim())
const isReady = (p: Person) => !!p.firstName.trim() && !!p.lastName.trim() && isEmail(p.email)

const toPerson = (m: GithubMember): Person => ({
  login: m.login,
  firstName: m.firstName,
  lastName: m.lastName,
  email: m.email ?? "",
  selected: m.status === "uninvited" && !!m.email,
  member: m.status === "member",
})

/** Reads the members of a GitHub organization or team and invites those who are not in VoteHub. */
export function ImportFromGitHub() {
  const [open, setOpen] = useState(false)
  const [busy, setBusy] = useState(false)
  return (
    // Closing unmounts the steps, which forgets the token. It waits while invitations go out.
    <Dialog open={open} onOpenChange={(o) => (o || !busy) && setOpen(o)}>
      <DialogTrigger asChild>
        <Button variant="outline">
          <GitHubIcon /> Import from GitHub
        </Button>
      </DialogTrigger>
      <DialogContent className="max-h-[calc(100dvh-2rem)] grid-cols-[minmax(0,1fr)] overflow-y-auto sm:max-w-3xl">
        <Steps onBusy={setBusy} onClose={() => setOpen(false)} />
      </DialogContent>
    </Dialog>
  )
}

function Steps({ onBusy, onClose }: { onBusy: (busy: boolean) => void; onClose: () => void }) {
  const [found, setFound] = useState<GithubImport>()
  const [outcome, setOutcome] = useState<Outcome>()
  if (outcome) return <Results outcome={outcome} onClose={onClose} />
  if (found) return <Choose found={found} onBusy={onBusy} onBack={() => setFound(undefined)} onDone={setOutcome} />
  return <Connect onFound={setFound} />
}

function Connect({ onFound }: { onFound: (found: GithubImport) => void }) {
  const { org, user } = useAdminContext()
  const [organization, setOrganization] = useState("")
  const [team, setTeam] = useState("")
  const [token, setToken] = useState("")
  const [tenantId, setTenantId] = useState(org.id)
  const read = useMutation({
    mutationFn: () => adminApi.importFromGithub(user.id, { tenantId, organization: organization.trim(), team: team.trim() || undefined, token: token.trim() }),
    onSuccess: onFound,
    // The mutation keeps no copy of the answer or the token once this step is gone.
    gcTime: 0,
  })
  return (
    <>
      <DialogHeader>
        <DialogTitle>Import from GitHub</DialogTitle>
        <DialogDescription>Read the members of a GitHub organization or team, then choose whom to invite.</DialogDescription>
      </DialogHeader>
      <form
        id="github-connect"
        className="grid gap-4"
        onSubmit={(e) => {
          e.preventDefault()
          read.mutate()
        }}
      >
        <div className="grid gap-4 sm:grid-cols-2">
          <div className="grid content-start gap-2">
            <Label htmlFor="gh-org">GitHub organization</Label>
            <Input id="gh-org" value={organization} onChange={(e) => setOrganization(e.target.value)} autoComplete="off" spellCheck={false} />
            <p className="text-xs text-muted-foreground">The name in its address, github.com/name</p>
          </div>
          <div className="grid content-start gap-2">
            <Label htmlFor="gh-team">Team</Label>
            <Input id="gh-team" value={team} onChange={(e) => setTeam(e.target.value)} autoComplete="off" spellCheck={false} />
            <p className="text-xs text-muted-foreground">Leave empty for the whole organization</p>
          </div>
        </div>
        <div className="grid gap-2">
          <Label htmlFor="gh-token">GitHub access token</Label>
          <Input id="gh-token" type="password" value={token} onChange={(e) => setToken(e.target.value)} autoComplete="off" />
          <p className="text-xs text-muted-foreground">
            <a href={TOKEN_PAGE} target="_blank" rel="noopener noreferrer" className="font-medium text-primary underline underline-offset-2">
              Create a token on GitHub
            </a>{" "}
            with the scopes read:org, read:user and user:email. VoteHub uses it once and does not store it.
          </p>
        </div>
        <div className="grid gap-2">
          <Label htmlFor="gh-tenant">Invite to</Label>
          <Select value={tenantId} onValueChange={setTenantId}>
            <SelectTrigger id="gh-tenant" className="w-full sm:w-72">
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
        {read.error && (
          <Alert variant="destructive">
            <AlertDescription>{read.error.message}</AlertDescription>
          </Alert>
        )}
      </form>
      <DialogFooter>
        <Button type="submit" form="github-connect" disabled={!organization.trim() || !token.trim() || read.isPending}>
          {read.isPending && <Loader2 className="animate-spin" />}
          Find members
        </Button>
      </DialogFooter>
    </>
  )
}

type Outcome = { results: GithubInvitationResult[]; people: Person[]; error?: string }

function Choose({ found, onBusy, onBack, onDone }: { found: GithubImport; onBusy: (busy: boolean) => void; onBack: () => void; onDone: (outcome: Outcome) => void }) {
  const { user } = useAdminContext()
  const queries = useQueryClient()
  const [people, setPeople] = useState(() => found.members.map(toPerson))
  const [role, setRole] = useState<Role>("voter")
  const [q, setQ] = useState("")
  const [sent, setSent] = useState<number>()

  const change = (login: string, to: Partial<Person>) => setPeople((all) => all.map((p) => (p.login === login ? { ...p, ...to } : p)))
  const open = people.filter((p) => !p.member)
  const chosen = open.filter((p) => p.selected)
  const incomplete = chosen.filter((p) => !isReady(p)).length
  const shown = people.filter((p) => `${p.login} ${p.firstName} ${p.lastName} ${p.email}`.toLowerCase().includes(q.trim().toLowerCase()))
  const selectable = shown.filter((p) => !p.member && isReady(p))
  const allSelected = selectable.length > 0 && selectable.every((p) => p.selected)

  const invite = async () => {
    const results: GithubInvitationResult[] = []
    let error: string | undefined
    onBusy(true)
    setSent(0)
    try {
      for (let i = 0; i < chosen.length; i += CHUNK) {
        const people = chosen.slice(i, i + CHUNK).map((p) => ({ login: p.login, email: p.email.trim(), firstName: p.firstName.trim(), lastName: p.lastName.trim() }))
        results.push(...(await adminApi.inviteFromGithub(user.id, found.id, { people, role })))
        setSent(i + people.length)
      }
    } catch (e) {
      // What went out before stays sent, so the last step lists it.
      error = e instanceof Error ? e.message : "The invitations stopped"
    }
    onBusy(false)
    void queries.invalidateQueries({ queryKey: ["admin"] })
    onDone({ results, people: chosen, error })
  }

  const sending = sent !== undefined
  return (
    <>
      <DialogHeader>
        <DialogTitle>Choose whom to invite</DialogTitle>
        <DialogDescription>
          {found.members.length} {found.members.length === 1 ? "member" : "members"} on GitHub, {open.length} not in VoteHub yet.
          {found.truncated && " The list is cut off here: import team by team to reach everyone."}
        </DialogDescription>
      </DialogHeader>
      {open.some((p) => !p.email) && (
        <p className="text-sm text-muted-foreground">Many people hide their email on GitHub. Enter it for those you want to invite.</p>
      )}
      <div className="flex flex-wrap items-center gap-3">
        <div className="relative min-w-48 flex-1">
          <Search className="absolute top-1/2 left-2.5 size-4 -translate-y-1/2 text-muted-foreground" />
          <Input className="pl-8" placeholder="Search members" aria-label="Search members" value={q} onChange={(e) => setQ(e.target.value)} />
        </div>
        <div className="flex items-center gap-3">
          <Label htmlFor="gh-role">Role</Label>
          <Select value={role} onValueChange={(v) => setRole(v as Role)} disabled={sending}>
            <SelectTrigger id="gh-role" className="w-44">
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              {ROLES.map((r) => (
                <SelectItem key={r} value={r}>
                  {ROLE_LABELS[r]}
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
        </div>
      </div>
      <div className="overflow-hidden rounded-lg border">
        <label className="flex cursor-pointer items-center gap-3 border-b bg-muted/40 px-3 py-2 text-xs font-medium text-muted-foreground">
          <Checkbox
            checked={allSelected}
            disabled={sending || selectable.length === 0}
            onCheckedChange={(on) => {
              const logins = new Set(selectable.map((p) => p.login))
              setPeople((all) => all.map((p) => (logins.has(p.login) ? { ...p, selected: on === true } : p)))
            }}
          />
          Select everyone with an email
        </label>
        <ul className="max-h-[45dvh] divide-y overflow-y-auto">
          {shown.map((p) => (
            <Row key={p.login} person={p} disabled={sending} onChange={(to) => change(p.login, to)} />
          ))}
          {shown.length === 0 && <li className="px-3 py-6 text-center text-sm text-muted-foreground">No members found</li>}
        </ul>
      </div>
      {sending && <Progress value={(sent / chosen.length) * 100} aria-label="Invitations sent" />}
      <DialogFooter className="items-center">
        {incomplete > 0 && <p className="text-sm text-destructive sm:mr-auto">Complete the name and email of {incomplete} selected {incomplete === 1 ? "person" : "people"}</p>}
        <Button variant="outline" onClick={onBack} disabled={sending}>
          <ArrowLeft /> Back
        </Button>
        <Button onClick={() => void invite()} disabled={sending || chosen.length === 0 || incomplete > 0}>
          {sending ? (
            <>
              <Loader2 className="animate-spin" /> Inviting {sent} of {chosen.length}
            </>
          ) : (
            `Invite ${chosen.length} ${chosen.length === 1 ? "person" : "people"}`
          )}
        </Button>
      </DialogFooter>
    </>
  )
}

function Row({ person: p, disabled, onChange }: { person: Person; disabled: boolean; onChange: (to: Partial<Person>) => void }) {
  return (
    <li className={cn("flex flex-wrap items-center gap-3 px-3 py-2", p.member && "text-muted-foreground")}>
      <Checkbox checked={p.selected} disabled={disabled || p.member} onCheckedChange={(on) => onChange({ selected: on === true })} aria-label={`Invite ${p.login}`} />
      <span className="w-32 truncate font-medium" title={p.login}>
        {p.login}
      </span>
      {p.member ? (
        <Badge variant="secondary" className="ml-auto">
          Already in VoteHub
        </Badge>
      ) : (
        <span className="grid min-w-56 flex-1 gap-2 sm:grid-cols-[1fr_1fr_1.6fr]">
          <Input className="h-8" value={p.firstName} disabled={disabled} aria-label={`First name of ${p.login}`} onChange={(e) => onChange({ firstName: e.target.value })} />
          <Input className="h-8" value={p.lastName} disabled={disabled} aria-label={`Last name of ${p.login}`} onChange={(e) => onChange({ lastName: e.target.value })} />
          <Input
            className="h-8"
            type="email"
            placeholder="Email"
            value={p.email}
            disabled={disabled}
            aria-label={`Email of ${p.login}`}
            aria-invalid={p.selected && !isEmail(p.email)}
            // Entering an address says this person is to be invited.
            onChange={(e) => onChange({ email: e.target.value, ...(isEmail(e.target.value) && !isEmail(p.email) && { selected: true }) })}
          />
        </span>
      )}
    </li>
  )
}

function describe(r: GithubInvitationResult | undefined): { text: string; ok: boolean } {
  switch (r?.status) {
    case "invited":
      return { text: r.githubLinked ? "Invited. Can sign in with GitHub, or set a password from the email" : "Invited. Sets a password from the email", ok: true }
    case "already_registered":
      return { text: "Not invited: this email already has a VoteHub account", ok: false }
    case "failed":
      return { text: "Not invited: something went wrong, try again", ok: false }
    default:
      return { text: "Not invited: the import stopped before this person", ok: false }
  }
}

function Results({ outcome, onClose }: { outcome: Outcome; onClose: () => void }) {
  const invited = outcome.results.filter((r) => r.status === "invited").length
  return (
    <>
      <DialogHeader>
        <DialogTitle>
          {invited} of {outcome.people.length} invited
        </DialogTitle>
        <DialogDescription>Each person invited gets an email. They appear in the list of users now.</DialogDescription>
      </DialogHeader>
      {outcome.error && (
        <Alert variant="destructive">
          <AlertDescription>{outcome.error}</AlertDescription>
        </Alert>
      )}
      <ul className="max-h-[50dvh] divide-y overflow-y-auto rounded-lg border">
        {outcome.people.map((p) => {
          const { text, ok } = describe(outcome.results.find((r) => r.login === p.login))
          return (
            <li key={p.login} className="flex items-start gap-3 px-3 py-2">
              {ok ? <Check className="mt-0.5 size-4 text-success-strong" /> : <CircleAlert className="mt-0.5 size-4 text-destructive" />}
              <span className="grid min-w-0">
                <span className="truncate font-medium">
                  {p.firstName} {p.lastName} · {p.email}
                </span>
                <span className="text-muted-foreground">{text}</span>
              </span>
            </li>
          )
        })}
      </ul>
      <DialogFooter>
        <Button onClick={onClose}>Done</Button>
      </DialogFooter>
    </>
  )
}
