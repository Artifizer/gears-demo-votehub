import { useQuery } from "@tanstack/react-query"

import { getSignupConfig } from "@/api/onboarding"
import { signIn } from "@/auth/auth"
import { webConfig } from "@/auth/config"
import { GitHubIcon, GoogleIcon } from "@/components/brand/social-icons"
import { Button } from "@/components/ui/button"

const PROVIDERS: Record<string, { name: string; icon?: React.ReactNode }> = {
  github: { name: "GitHub", icon: <GitHubIcon /> },
  google: { name: "Google", icon: <GoogleIcon /> },
  demo: { name: "Demo social account" },
}

export const useSignupConfig = () => useQuery({ queryKey: ["signup-config"], queryFn: getSignupConfig })

/** Sign-in with the social providers this deployment has. */
export function SocialButtons({ returnTo = "/" }: { returnTo?: string }) {
  const config = useSignupConfig()
  const providers = webConfig().sign_in === "keycloak" ? (config.data?.social_providers ?? []) : []
  if (providers.length === 0) return null
  return (
    <div className="space-y-2">
      <div className="flex items-center gap-3 text-xs text-muted-foreground before:h-px before:flex-1 before:bg-border after:h-px after:flex-1 after:bg-border">or</div>
      {providers.map((id) => (
        <Button key={id} variant="outline" className="w-full" onClick={() => void signIn(returnTo, id)}>
          {PROVIDERS[id]?.icon}
          Continue with {PROVIDERS[id]?.name ?? id}
        </Button>
      ))}
    </div>
  )
}
