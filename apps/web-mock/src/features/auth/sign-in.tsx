import { useQueryClient } from "@tanstack/react-query"
import { ChevronRight, LogIn } from "lucide-react"
import { Link, Navigate, useNavigate, useSearchParams } from "react-router"

import { signIn, signInDemo, useAuth } from "@/auth/auth"
import { DEMO_ACCOUNTS, webConfig } from "@/auth/config"
import { Button } from "@/components/ui/button"
import { isMock } from "@/api/mode"
import { initials } from "@/lib/format"

import { AuthLayout } from "./auth-layout"
import { SocialButtons, useSignupConfig } from "./social"

export function SignInPage() {
  const auth = useAuth()
  const navigate = useNavigate()
  const queries = useQueryClient()
  const [params] = useSearchParams()
  const config = useSignupConfig()
  const next = params.get("next") ?? "/"
  const to = next.startsWith("/") && !next.startsWith("//") ? next : "/"

  if (isMock("access") || auth.status === "signed-in") return <Navigate to={to} replace />

  const footer = config.data?.self_registration && (
    <>
      New to VoteHub?{" "}
      <Link to="/sign-up" className="font-medium text-primary underline-offset-4 hover:underline">
        Create an organization
      </Link>
    </>
  )

  if (webConfig().sign_in === "demo")
    return (
      <AuthLayout
        title="Choose a demo user"
        description="This development server has no identity provider. make demo starts one with real sign-in."
        footer={footer}
      >
        <ul className="-mx-2">
          {DEMO_ACCOUNTS.map((a) => (
            <li key={a.username}>
              <button
                type="button"
                className="flex w-full items-center gap-3 rounded-lg px-2 py-2 text-left hover:bg-muted focus-visible:ring-2 focus-visible:ring-ring focus-visible:outline-none"
                onClick={() => {
                  queries.clear()
                  signInDemo(a.username)
                  void navigate(to, { replace: true })
                }}
              >
                <span className="flex size-8 items-center justify-center rounded-full bg-primary/10 text-xs font-semibold text-primary">{initials(a.name)}</span>
                <span className="grid flex-1 leading-tight">
                  <span className="text-sm font-medium">{a.name}</span>
                  <span className="text-xs text-muted-foreground">{a.about}</span>
                </span>
                <ChevronRight className="size-4 text-muted-foreground" />
              </button>
            </li>
          ))}
        </ul>
      </AuthLayout>
    )

  return (
    <AuthLayout title="Sign in to VoteHub" description="Use your email and password, or a connected account." footer={footer}>
      <Button className="w-full" onClick={() => void signIn(to)}>
        <LogIn /> Sign in
      </Button>
      <SocialButtons returnTo={to} />
    </AuthLayout>
  )
}
