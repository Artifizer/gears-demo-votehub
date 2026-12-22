import { Building2, ChevronsUpDown } from "lucide-react"
import { NavLink, Outlet } from "react-router"

import { NAV } from "@/app/nav"
import { LogoMark } from "@/components/brand/logo"
import { OrgMenu, PanelMenu, UserMenu } from "@/components/layout/shell-menus"
import { DropdownMenu, DropdownMenuTrigger } from "@/components/ui/dropdown-menu"
import { initials } from "@/lib/format"
import { PANELS, useSession, type PanelId } from "@/lib/session"

/**
 * Shell for skins with their own navigation. The markup is the same for all of them;
 * styles/<skin>.css turns the header into a bar, folder tabs, a side column or a dock.
 */
export function HeaderShell({ panel }: { panel: Exclude<PanelId, "vote"> }) {
  const { user, organization } = useSession()
  const items = NAV[panel].flatMap((s) => s.items)

  return (
    <div data-slot="shell">
      <header data-slot="shell-header">
        <DropdownMenu>
          <DropdownMenuTrigger data-slot="shell-brand" aria-label={`VoteHub, ${PANELS[panel].name}. Switch panel`}>
            <LogoMark />
            <span data-slot="logo-name">VoteHub</span>
            <ChevronsUpDown />
          </DropdownMenuTrigger>
          <PanelMenu current={panel} align="start" sideOffset={6} />
        </DropdownMenu>
        <nav data-slot="shell-nav" aria-label={PANELS[panel].name}>
          {items.map((item) => (
            <NavLink key={item.to} to={item.to} end={item.to === PANELS[panel].path}>
              <item.icon />
              <span data-label="full">{item.title}</span>
              <span data-label="short">{item.short ?? item.title}</span>
            </NavLink>
          ))}
        </nav>
        <DropdownMenu>
          <DropdownMenuTrigger data-slot="shell-org" aria-label={`Organization: ${organization.name}. Switch organization`}>
            <Building2 />
            <span>{organization.name}</span>
            <ChevronsUpDown />
          </DropdownMenuTrigger>
          <OrgMenu align="end" sideOffset={6} />
        </DropdownMenu>
        <DropdownMenu>
          <DropdownMenuTrigger data-slot="shell-user" aria-label={`${user.name}. Account and appearance`}>
            <i aria-hidden>{initials(user.name)}</i>
            <span>{user.name}</span>
          </DropdownMenuTrigger>
          <UserMenu align="end" sideOffset={6} />
        </DropdownMenu>
      </header>
      <main data-slot="shell-main">
        <Outlet />
      </main>
      <footer data-slot="shell-footer">Your choices are never logged or shared.</footer>
    </div>
  )
}
