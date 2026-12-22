import { useMutation, useQueryClient } from "@tanstack/react-query"
import { useState } from "react"
import { Navigate, useNavigate } from "react-router"

import { signUpSocial } from "@/api/onboarding"
import { renewToken, signOut, useAuth } from "@/auth/auth"
import { Alert, AlertDescription } from "@/components/ui/alert"
import { Button } from "@/components/ui/button"
import { Input } from "@/components/ui/input"
import { Label } from "@/components/ui/label"

import { AuthLayout } from "./auth-layout"
import { useSignupConfig } from "./social"

/** The last step of a first social sign-in: the user has no organization yet. */
export function NewOrganizationPage() {
  const auth = useAuth()
  const navigate = useNavigate()
  const queries = useQueryClient()
  const [name, setName] = useState("")
  const config = useSignupConfig()
  const create = useMutation({
    mutationFn: async () => {
      await signUpSocial(name.trim())
      await renewToken()
    },
    onSuccess: () => {
      queries.clear()
      void navigate("/", { replace: true })
    },
  })

  if (auth.status !== "signed-in") return <Navigate to="/sign-in" replace />
  if (auth.account.tenantId && !create.isPending) return <Navigate to="/" replace />

  if (config.data && !config.data.self_registration)
    return (
      <AuthLayout
        title={`Welcome, ${auth.account.name}`}
        description="Your account does not belong to an organization yet. Ask an administrator of your organization to invite you, then sign in with the email that got the invitation."
      >
        <Button type="button" variant="outline" onClick={() => void signOut()}>
          Sign out
        </Button>
      </AuthLayout>
    )

  return (
    <AuthLayout title={`Welcome, ${auth.account.name}`} description="Name your organization to finish. If you were invited, sign in with the email that got the invitation instead.">
      <form
        className="grid gap-4"
        onSubmit={(e) => {
          e.preventDefault()
          create.mutate()
        }}
      >
        <div className="grid gap-2">
          <Label htmlFor="organization">Organization</Label>
          <Input id="organization" value={name} onChange={(e) => setName(e.target.value)} autoComplete="organization" />
        </div>
        {create.error && (
          <Alert variant="destructive">
            <AlertDescription>{create.error.message}</AlertDescription>
          </Alert>
        )}
        <div className="flex gap-2">
          <Button type="submit" disabled={name.trim().length < 2 || create.isPending}>
            Create organization
          </Button>
          <Button type="button" variant="outline" onClick={() => void signOut()}>
            Sign out
          </Button>
        </div>
      </form>
    </AuthLayout>
  )
}
