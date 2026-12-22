import { useQuery } from "@tanstack/react-query"
import { LoaderCircle } from "lucide-react"
import { Navigate, Outlet, useLocation } from "react-router"

import { isMock } from "@/api/mode"
import { loadUser } from "@/api/platform"
import { signOut, useAuth, type Account } from "@/auth/auth"
import { Button } from "@/components/ui/button"
import { MockSessionProvider, SessionProvider } from "@/lib/session"

import { AuthLayout } from "./auth-layout"

/** Pages behind it have a signed-in user with an organization. */
export function RequireSession() {
  if (isMock("access"))
    return (
      <MockSessionProvider>
        <Outlet />
      </MockSessionProvider>
    )
  return <SignedIn />
}

function SignedIn() {
  const auth = useAuth()
  const { pathname, search } = useLocation()
  if (auth.status !== "signed-in") {
    const next = pathname === "/" ? "" : `?${new URLSearchParams({ next: pathname + search }).toString()}`
    return <Navigate to={`/sign-in${next}`} replace />
  }
  if (!auth.account.tenantId) return <Navigate to="/sign-up/organization" replace />
  return <WithAccess account={auth.account} />
}

function WithAccess({ account }: { account: Account }) {
  const user = useQuery({ queryKey: ["session", account.username], queryFn: () => loadUser(account) })
  if (user.isPending)
    return (
      <div className="flex min-h-svh items-center justify-center" role="status" aria-label="Loading your organization">
        <LoaderCircle className="size-6 animate-spin text-muted-foreground" />
      </div>
    )
  if (!user.data)
    return (
      <AuthLayout title="Your organization could not be loaded" description={user.error?.message}>
        <div className="flex gap-2">
          <Button onClick={() => void user.refetch()}>Try again</Button>
          <Button variant="outline" onClick={() => void signOut()}>
            Sign out
          </Button>
        </div>
      </AuthLayout>
    )
  return (
    <SessionProvider key={user.data.id} user={user.data}>
      <Outlet />
    </SessionProvider>
  )
}
