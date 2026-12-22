import { Building2, ChevronsUpDown } from "lucide-react"
import { Link, NavLink, useLocation } from "react-router"

import { NAV, PANEL_ICONS } from "@/app/nav"
import { LogoMark } from "@/components/brand/logo"
import { OrgMenu, PanelMenu, UserMenu } from "@/components/layout/shell-menus"
import { Avatar, AvatarFallback } from "@/components/ui/avatar"
import { DropdownMenu, DropdownMenuTrigger } from "@/components/ui/dropdown-menu"
import {
  Sidebar,
  SidebarContent,
  SidebarFooter,
  SidebarGroup,
  SidebarGroupContent,
  SidebarGroupLabel,
  SidebarHeader,
  SidebarMenu,
  SidebarMenuButton,
  SidebarMenuItem,
  SidebarMenuSub,
  SidebarMenuSubButton,
  SidebarMenuSubItem,
  SidebarRail,
  useSidebar,
} from "@/components/ui/sidebar"
import { initials } from "@/lib/format"
import { PANELS, useSession, type PanelId } from "@/lib/session"
import { tenantPath } from "@/api/directory"

export function AppSidebar({ panel }: { panel: Exclude<PanelId, "vote"> }) {
  const { pathname, search } = useLocation()
  const { roles } = useSession()
  const root = PANELS[panel].path
  const sections = NAV[panel]
    .map((s) => ({ ...s, items: s.items.filter((i) => !i.roles || i.roles.some((r) => roles.includes(r))) }))
    .filter((s) => s.items.length > 0)

  return (
    <Sidebar collapsible="icon" variant="inset">
      <SidebarHeader>
        <PanelSwitcher current={panel} />
        <OrgSwitcher />
      </SidebarHeader>
      <SidebarContent>
        {sections.map((section, i) => (
          <SidebarGroup key={section.label ?? i}>
            {section.label && <SidebarGroupLabel>{section.label}</SidebarGroupLabel>}
            <SidebarGroupContent>
              <SidebarMenu>
                {section.items.map((item) => {
                  const active = item.to === root ? pathname === root : pathname.startsWith(item.to)
                  return (
                    <SidebarMenuItem key={item.to}>
                      <SidebarMenuButton asChild isActive={active} tooltip={item.title}>
                        <NavLink to={item.to} end={item.to === root}>
                          <item.icon />
                          <span>{item.title}</span>
                        </NavLink>
                      </SidebarMenuButton>
                      {item.children && (
                        <SidebarMenuSub>
                          {item.children.map((child) => {
                            const isCurrent = pathname + search === child.to
                            return (
                              <SidebarMenuSubItem key={child.to}>
                                <SidebarMenuSubButton asChild isActive={isCurrent}>
                                  <Link to={child.to} aria-current={isCurrent ? "page" : undefined}>
                                    {child.title}
                                  </Link>
                                </SidebarMenuSubButton>
                              </SidebarMenuSubItem>
                            )
                          })}
                        </SidebarMenuSub>
                      )}
                    </SidebarMenuItem>
                  )
                })}
              </SidebarMenu>
            </SidebarGroupContent>
          </SidebarGroup>
        ))}
      </SidebarContent>
      <SidebarFooter>
        <UserButton />
      </SidebarFooter>
      <SidebarRail />
    </Sidebar>
  )
}

/** Brand block that doubles as the panel switcher. */
function PanelSwitcher({ current }: { current: PanelId }) {
  const { isMobile } = useSidebar()
  const Icon = PANEL_ICONS[current]

  return (
    <SidebarMenu>
      <SidebarMenuItem>
        <DropdownMenu>
          <DropdownMenuTrigger asChild>
            <SidebarMenuButton size="lg" className="data-[state=open]:bg-sidebar-accent">
              <LogoMark />
              <div className="grid flex-1 text-left leading-tight">
                <span className="truncate font-semibold tracking-tight">VoteHub</span>
                <span className="flex items-center gap-1 truncate text-xs text-muted-foreground">
                  <Icon className="size-3" />
                  {PANELS[current].name}
                </span>
              </div>
              <ChevronsUpDown className="ml-auto size-4 text-muted-foreground" />
            </SidebarMenuButton>
          </DropdownMenuTrigger>
          <PanelMenu current={current} align="start" side={isMobile ? "bottom" : "right"} sideOffset={4} />
        </DropdownMenu>
      </SidebarMenuItem>
    </SidebarMenu>
  )
}

/** The organization the user acts in (PRD VH-TA-008): their tenant and where they hold roles. */
function OrgSwitcher() {
  const { organization } = useSession()
  const { isMobile } = useSidebar()
  const path = tenantPath(organization.id)
  const parent = path.length > 1 ? path[path.length - 2] : undefined

  return (
    <SidebarMenu>
      <SidebarMenuItem>
        <DropdownMenu>
          <DropdownMenuTrigger asChild>
            <SidebarMenuButton
              tooltip={organization.name}
              className="h-auto border bg-sidebar py-1.5 shadow-xs data-[state=open]:bg-sidebar-accent"
            >
              <Building2 className="text-muted-foreground" />
              <div className="grid flex-1 text-left leading-tight">
                <span className="truncate text-sm font-medium">{organization.name}</span>
                {parent && parent.kind !== "root" && (
                  <span className="truncate text-[11px] text-muted-foreground">{parent.name}</span>
                )}
              </div>
              <ChevronsUpDown className="ml-auto size-3.5 text-muted-foreground" />
            </SidebarMenuButton>
          </DropdownMenuTrigger>
          <OrgMenu align="start" side={isMobile ? "bottom" : "right"} sideOffset={4} />
        </DropdownMenu>
      </SidebarMenuItem>
    </SidebarMenu>
  )
}

function UserButton() {
  const { user } = useSession()
  const { isMobile } = useSidebar()

  return (
    <SidebarMenu>
      <SidebarMenuItem>
        <DropdownMenu>
          <DropdownMenuTrigger asChild>
            <SidebarMenuButton size="lg" className="data-[state=open]:bg-sidebar-accent">
              <Avatar className="size-8 rounded-lg">
                <AvatarFallback className="rounded-lg bg-primary/10 text-xs font-semibold text-primary">
                  {initials(user.name)}
                </AvatarFallback>
              </Avatar>
              <div className="grid flex-1 text-left text-sm leading-tight">
                <span className="truncate font-medium">{user.name}</span>
                <span className="truncate text-xs text-muted-foreground">{user.email}</span>
              </div>
              <ChevronsUpDown className="ml-auto size-4 text-muted-foreground" />
            </SidebarMenuButton>
          </DropdownMenuTrigger>
          <UserMenu align="end" side={isMobile ? "bottom" : "right"} sideOffset={4} />
        </DropdownMenu>
      </SidebarMenuItem>
    </SidebarMenu>
  )
}
