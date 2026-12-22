import { Download, ExternalLink, KeyRound, ShieldCheck } from "lucide-react"
import type { ReactNode } from "react"

import { PageHeader } from "@/components/common/page-header"
import { isMock } from "@/api/mode"
import { useAuth } from "@/auth/auth"
import { webConfig } from "@/auth/config"
import { GitHubIcon, GoogleIcon } from "@/components/brand/social-icons"
import { Avatar, AvatarFallback } from "@/components/ui/avatar"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card"
import { Input } from "@/components/ui/input"
import { Label } from "@/components/ui/label"
import { dateTime, initials, relativeTime } from "@/lib/format"
import { useSession } from "@/lib/session"
import { AppearanceCard } from "@/skins/appearance-card"
import { tenantById } from "@/api/directory"

export function ProfilePage() {
  const { user } = useSession()
  const auth = useAuth()
  const verified = isMock("access") || (auth.status === "signed-in" && auth.account.emailVerified)
  const authority = webConfig().oidc_authority
  const account = authority && `${authority}/account`

  return (
    <div className="space-y-6">
      <PageHeader
        title="Profile"
        description="Your account lives in the VoteHub identity provider (Keycloak); changes open its account pages."
        actions={
          account && (
            <Button variant="outline" asChild>
              <a href={account} target="_blank" rel="noreferrer">
                Open account settings <ExternalLink />
              </a>
            </Button>
          )
        }
      />

      <Card>
        <CardContent className="flex flex-col gap-6 sm:flex-row sm:items-center">
          <Avatar className="size-16 rounded-2xl">
            <AvatarFallback className="rounded-2xl bg-gradient-to-br from-primary to-brand-to text-lg font-semibold text-primary-foreground">
              {initials(user.name)}
            </AvatarFallback>
          </Avatar>
          <div className="flex-1 space-y-1">
            <p className="text-lg font-semibold tracking-tight">{user.name}</p>
            <p className="text-sm text-muted-foreground">{user.title}</p>
            <p className="text-sm text-muted-foreground">{tenantById(user.tenantId)?.name}</p>
          </div>
          {user.lastSignIn && (
            <div className="text-sm text-muted-foreground sm:text-right">
              <p>Last sign-in</p>
              <p className="font-medium text-foreground" title={dateTime(user.lastSignIn)}>
                {relativeTime(user.lastSignIn)}
              </p>
            </div>
          )}
        </CardContent>
      </Card>

      <div className="grid gap-6 lg:grid-cols-2">
        <Card>
          <CardHeader>
            <CardTitle className="text-base">Personal details</CardTitle>
            <CardDescription>Managed in your identity account.</CardDescription>
          </CardHeader>
          <CardContent className="space-y-4">
            <div className="grid gap-2">
              <Label htmlFor="name">Full name</Label>
              <Input id="name" value={user.name} readOnly />
            </div>
            <div className="grid gap-2">
              <Label htmlFor="email">Email</Label>
              <div className="relative">
                <Input id="email" value={user.email} readOnly className="pr-24" />
                {verified && (
                  <Badge variant="secondary" className="absolute top-1/2 right-2 -translate-y-1/2 bg-success/12 text-success-strong">
                    Verified
                  </Badge>
                )}
              </div>
            </div>
          </CardContent>
        </Card>

        <Card>
          <CardHeader>
            <CardTitle className="text-base">Sign-in methods</CardTitle>
            <CardDescription>Ways you can sign in to VoteHub.</CardDescription>
          </CardHeader>
          {isMock("access") ? (
            <CardContent className="divide-y rounded-lg border p-0">
              <Method icon={<KeyRound className="size-4" />} name="Password" detail="Email and password" linked={user.signInMethods.includes("password")} action="Change" />
              <Method icon={<GitHubIcon />} name="GitHub" detail="Social sign-in" linked={user.signInMethods.includes("github")} />
              <Method icon={<GoogleIcon />} name="Google" detail="Social sign-in" linked={user.signInMethods.includes("google")} />
            </CardContent>
          ) : (
            <CardContent className="space-y-3 text-sm text-muted-foreground">
              <p>Your password, connected GitHub and Google accounts and active sessions are in your identity account.</p>
              {account ? (
                <Button variant="outline" size="sm" asChild>
                  <a href={`${account}/account-security/signing-in`} target="_blank" rel="noreferrer">
                    <KeyRound /> Manage sign-in methods
                  </a>
                </Button>
              ) : (
                <p>Demo users sign in without one.</p>
              )}
            </CardContent>
          )}
        </Card>
      </div>

      <AppearanceCard />

      <Card>
        <CardContent className="flex items-start gap-3 text-sm">
          <ShieldCheck className="mt-0.5 size-4 shrink-0 text-primary" />
          <div className="space-y-1">
            <p className="font-medium">Your votes are private</p>
            <p className="text-muted-foreground">
              VoteHub never logs, traces or notifies ballot choices. For secret ballots your participation and your choices
              are stored apart, so managers and administrators cannot link them. Only someone who runs the VoteHub server
              itself, with its encryption key, could.
            </p>
          </div>
          <Button variant="ghost" size="sm" className="ml-auto shrink-0">
            <Download />
            Export my data
          </Button>
        </CardContent>
      </Card>
    </div>
  )
}

function Method({ icon, name, detail, linked, action }: { icon: ReactNode; name: string; detail: string; linked: boolean; action?: string }) {
  return (
    <div className="flex items-center gap-3 px-4 py-3">
      <span className="flex size-9 items-center justify-center rounded-lg border bg-background">{icon}</span>
      <div className="flex-1">
        <p className="text-sm font-medium">{name}</p>
        <p className="text-xs text-muted-foreground">{detail}</p>
      </div>
      {linked ? (
        <div className="flex items-center gap-2">
          <Badge variant="secondary">Connected</Badge>
          {action && (
            <Button variant="ghost" size="sm">
              {action}
            </Button>
          )}
        </div>
      ) : (
        <Button variant="outline" size="sm">
          Connect
        </Button>
      )}
    </div>
  )
}
