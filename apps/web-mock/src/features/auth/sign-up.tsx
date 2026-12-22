import { zodResolver } from "@hookform/resolvers/zod"
import { useMutation } from "@tanstack/react-query"
import { MailCheck } from "lucide-react"
import type { ComponentProps } from "react"
import { useForm } from "react-hook-form"
import { Link } from "react-router"
import { z } from "zod"

import { ProblemError } from "@/api/client"
import { signUp } from "@/api/onboarding"
import { webConfig } from "@/auth/config"
import { Alert, AlertDescription } from "@/components/ui/alert"
import { Button } from "@/components/ui/button"
import { Input } from "@/components/ui/input"
import { Label } from "@/components/ui/label"

import { AuthLayout } from "./auth-layout"
import { SocialButtons, useSignupConfig } from "./social"

const schema = z.object({
  organization: z.string().trim().min(2, "Enter the name of your organization"),
  name: z.string().trim().min(2, "Enter your name"),
  email: z.email("Enter a valid email"),
  password: z.string().min(12, "Use at least 12 characters"),
})
type Values = z.infer<typeof schema>

const signInLink = (
  <>
    Already have an account?{" "}
    <Link to="/sign-in" className="font-medium text-primary underline-offset-4 hover:underline">
      Sign in
    </Link>
  </>
)

/** Self-registration: a new organization with its first tenant admin. */
export function SignUpPage() {
  const config = useSignupConfig()
  const form = useForm<Values>({ resolver: zodResolver(schema), defaultValues: { organization: "", name: "", email: "", password: "" } })
  const create = useMutation({
    mutationFn: signUp,
    onError: (e) => {
      if (!(e instanceof ProblemError)) return
      for (const [field, message] of Object.entries(e.fields)) if (field in schema.shape) form.setError(field as keyof Values, { message })
    },
  })

  if (config.data && !config.data.self_registration)
    return <AuthLayout title="Sign-up is closed" description="Ask your organization's administrator for an invitation." footer={signInLink} />
  if (create.data) return <Accepted email={form.getValues("email")} pending={create.data.status === "pending_verification" && webConfig().sign_in === "keycloak"} />

  const field = (name: keyof Values, label: string, props?: ComponentProps<typeof Input>) => {
    const error = form.formState.errors[name]?.message
    return (
      <div className="grid gap-2">
        <Label htmlFor={name}>{label}</Label>
        <Input id={name} aria-invalid={!!error || undefined} aria-describedby={error ? `${name}-error` : undefined} {...props} {...form.register(name)} />
        {error && (
          <p id={`${name}-error`} className="text-sm text-destructive">
            {error}
          </p>
        )}
      </div>
    )
  }

  return (
    <AuthLayout title="Create your organization" description="You become its administrator. The free plan needs no payment." footer={signInLink}>
      <form className="grid gap-4" noValidate onSubmit={form.handleSubmit((v) => create.mutate(v))}>
        {field("organization", "Organization", { placeholder: "e.g. Westmoor University", autoComplete: "organization" })}
        {field("name", "Your name", { autoComplete: "name" })}
        {field("email", "Email", { type: "email", autoComplete: "email" })}
        {field("password", "Password", { type: "password", autoComplete: "new-password" })}
        {create.error && (
          <Alert variant="destructive">
            <AlertDescription>{create.error.message}</AlertDescription>
          </Alert>
        )}
        <Button type="submit" disabled={create.isPending}>
          {create.isPending ? "Creating…" : "Create organization"}
        </Button>
      </form>
      <SocialButtons />
    </AuthLayout>
  )
}

function Accepted({ email, pending }: { email: string; pending: boolean }) {
  const mail = webConfig().mail_url
  if (!pending)
    return (
      <AuthLayout
        title="Your organization is ready"
        description={
          webConfig().sign_in === "demo"
            ? "Without real sign-in, only the demo users can be used here. A platform administrator sees the new organization under Tenants."
            : "Sign in to open it."
        }
      >
        <Button asChild>
          <Link to="/sign-in">Go to sign-in</Link>
        </Button>
      </AuthLayout>
    )
  return (
    <AuthLayout title="Confirm your email" description={`We sent a link to ${email}. Open it, then sign in.`}>
      <div className="flex flex-wrap gap-2">
        {mail && (
          <Button asChild>
            <a href={mail} target="_blank" rel="noreferrer">
              <MailCheck /> Open the demo inbox
            </a>
          </Button>
        )}
        <Button variant="outline" asChild>
          <Link to="/sign-in">Go to sign-in</Link>
        </Button>
      </div>
    </AuthLayout>
  )
}
