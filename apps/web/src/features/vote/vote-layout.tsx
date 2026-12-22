import { FlaskConical, X } from "lucide-react"
import type { ReactNode } from "react"
import { Link } from "react-router"

import { mocks } from "@/api/mock"
import { ALL_MOCK } from "@/api/mode"
import { Logo } from "@/components/brand/logo"
import { MockBadge } from "@/components/common/mock-badge"
import { Button } from "@/components/ui/button"
import { useSkinAudience } from "@/skins/skin-provider"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu"

/** Voting panel chrome: no sidebar, one column, designed for 360-px screens first (VH-SP-007). */
export function VoteLayout({ org, mock, children }: { org?: string; mock: boolean; children: ReactNode }) {
  useSkinAudience("voter")
  return (
    <div data-slot="vote-shell" className="flex min-h-svh flex-col bg-muted/40">
      <header data-slot="vote-header" className="sticky top-0 z-10 border-b bg-background/85 backdrop-blur">
        <div className="mx-auto flex h-14 max-w-2xl items-center gap-3 px-4">
          <Link to="/me" aria-label="VoteHub home">
            <Logo />
          </Link>
          {org && <span className="hidden truncate border-l pl-3 text-sm text-muted-foreground sm:block">{org}</span>}
          <div className="ml-auto flex items-center gap-1">
            {mock && <MockBadge />}
            {mocks && (mock || ALL_MOCK) && <DemoStates links={mocks.demoLinks} />}
            <Button variant="ghost" size="icon" asChild>
              <Link to="/me" aria-label="Leave the ballot">
                <X />
              </Link>
            </Button>
          </div>
        </div>
      </header>
      <main data-slot="vote-main" className="mx-auto w-full max-w-2xl flex-1 px-4 py-6 sm:py-10">{children}</main>
      <footer data-slot="vote-footer" className="pb-6 text-center text-xs text-muted-foreground">
        Your choices are never logged or shared. Powered by VoteHub.
      </footer>
    </div>
  )
}

function DemoStates({ links }: { links: { label: string; to: string }[] }) {
  return (
    <DropdownMenu>
      <DropdownMenuTrigger asChild>
        <Button variant="ghost" size="icon" aria-label="Preview voting states">
          <FlaskConical />
        </Button>
      </DropdownMenuTrigger>
      <DropdownMenuContent align="end" className="min-w-64">
        <DropdownMenuLabel className="text-xs text-muted-foreground">Preview states (mock only)</DropdownMenuLabel>
        {links.map((l) => (
          <DropdownMenuItem key={l.to} asChild>
            <Link to={l.to}>{l.label}</Link>
          </DropdownMenuItem>
        ))}
      </DropdownMenuContent>
    </DropdownMenu>
  )
}
