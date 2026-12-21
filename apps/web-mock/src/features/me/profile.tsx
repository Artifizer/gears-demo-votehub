import { Download, ExternalLink, KeyRound, ShieldCheck } from "lucide-react"
import type { ReactNode } from "react"

import { PageHeader } from "@/components/common/page-header"
import { Avatar, AvatarFallback } from "@/components/ui/avatar"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card"
import { Input } from "@/components/ui/input"
import { Label } from "@/components/ui/label"
import { dateTime, initials, relativeTime } from "@/lib/format"
import { useSession } from "@/lib/session"
import { AppearanceCard } from "@/skins/appearance-card"
import { tenantById } from "@/mocks/api"

function GitHubIcon() {
  return (
    <svg viewBox="0 0 24 24" className="size-4" fill="currentColor" aria-hidden>
      <path d="M12 .5a11.5 11.5 0 0 0-3.64 22.41c.58.1.79-.25.79-.56v-2c-3.2.7-3.88-1.37-3.88-1.37-.53-1.33-1.28-1.69-1.28-1.69-1.05-.71.08-.7.08-.7 1.16.08 1.77 1.19 1.77 1.19 1.03 1.77 2.7 1.26 3.36.96.1-.75.4-1.26.73-1.55-2.56-.29-5.25-1.28-5.25-5.69 0-1.26.45-2.29 1.19-3.1-.12-.29-.52-1.46.11-3.05 0 0 .97-.31 3.17 1.18a11 11 0 0 1 5.77 0c2.2-1.49 3.17-1.18 3.17-1.18.63 1.59.23 2.76.11 3.05.74.81 1.19 1.84 1.19 3.1 0 4.42-2.7 5.4-5.27 5.68.41.36.78 1.06.78 2.14v3.17c0 .31.21.67.8.56A11.5 11.5 0 0 0 12 .5Z" />
    </svg>
  )
}

function GoogleIcon() {
  return (
    <svg viewBox="0 0 24 24" className="size-4" aria-hidden>
      <path fill="#4285F4" d="M23.5 12.27c0-.85-.08-1.67-.22-2.45H12v4.63h6.45a5.5 5.5 0 0 1-2.4 3.61v3h3.88c2.27-2.09 3.57-5.17 3.57-8.79Z" />
      <path fill="#34A853" d="M12 24c3.24 0 5.96-1.07 7.94-2.9l-3.88-3.01c-1.08.72-2.45 1.15-4.06 1.15-3.12 0-5.77-2.11-6.71-4.95H1.28v3.11A12 12 0 0 0 12 24Z" />
      <path fill="#FBBC05" d="M5.29 14.29a7.2 7.2 0 0 1 0-4.58V6.6H1.28a12 12 0 0 0 0 10.8l4.01-3.11Z" />
      <path fill="#EA4335" d="M12 4.76c1.76 0 3.34.61 4.59 1.8l3.44-3.44A11.97 11.97 0 0 0 1.28 6.6l4.01 3.11C6.23 6.87 8.88 4.76 12 4.76Z" />
    </svg>
  )
}

export function ProfilePage() {
  const { user } = useSession()

  return (
    <div className="space-y-6">
      <PageHeader
        title="Profile"
        description="Your account lives in the VoteHub identity provider (Keycloak); changes open its account pages."
        actions={
          <Button variant="outline">
            Open account settings <ExternalLink />
          </Button>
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
          <div className="text-sm text-muted-foreground sm:text-right">
            <p>Last sign-in</p>
            <p className="font-medium text-foreground" title={dateTime(user.lastSignIn)}>
              {relativeTime(user.lastSignIn)}
            </p>
          </div>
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
                <Badge variant="secondary" className="absolute top-1/2 right-2 -translate-y-1/2 bg-success/12 text-success-strong">
                  Verified
                </Badge>
              </div>
            </div>
          </CardContent>
        </Card>

        <Card>
          <CardHeader>
            <CardTitle className="text-base">Sign-in methods</CardTitle>
            <CardDescription>Ways you can sign in to VoteHub.</CardDescription>
          </CardHeader>
          <CardContent className="divide-y rounded-lg border p-0">
            <Method icon={<KeyRound className="size-4" />} name="Password" detail="Email and password" linked={user.signInMethods.includes("password")} action="Change" />
            <Method icon={<GitHubIcon />} name="GitHub" detail="Social sign-in" linked={user.signInMethods.includes("github")} />
            <Method icon={<GoogleIcon />} name="Google" detail="Social sign-in" linked={user.signInMethods.includes("google")} />
          </CardContent>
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
              are stored apart, so no one — including administrators — can link them.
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
