import { useQueryClient } from "@tanstack/react-query"
import { LoaderCircle } from "lucide-react"
import { useEffect, useState } from "react"
import { Link, useNavigate } from "react-router"

import { finishSignIn } from "@/auth/auth"
import { Button } from "@/components/ui/button"

import { AuthLayout } from "./auth-layout"

/** Where Keycloak sends the user back with a code. */
export function AuthCallbackPage() {
  const navigate = useNavigate()
  const queries = useQueryClient()
  const [error, setError] = useState<string>()

  useEffect(() => {
    finishSignIn().then(
      (to) => {
        queries.clear()
        void navigate(to, { replace: true })
      },
      (e: unknown) => setError(e instanceof Error ? e.message : String(e)),
    )
  }, [navigate, queries])

  if (error)
    return (
      <AuthLayout title="Sign-in did not finish" description={error}>
        <Button asChild>
          <Link to="/sign-in">Sign in again</Link>
        </Button>
      </AuthLayout>
    )
  return (
    <div className="flex min-h-svh items-center justify-center" role="status" aria-label="Signing in">
      <LoaderCircle className="size-6 animate-spin text-muted-foreground" />
    </div>
  )
}
