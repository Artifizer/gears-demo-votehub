import { Building2, Check, ChevronsUpDown, GitBranch, LogOut, Monitor, Moon, Sun, UserCog } from "lucide-react"
import { useTheme } from "@/lib/theme"
import { NavLink, useLocation, useNavigate } from "react-router"

import { NAV, PANEL_ICONS } from "@/app/nav"
import { isMock } from "@/api/mode"
import { signOut } from "@/auth/auth"
import { LogoMark } from "@/components/brand/logo"
import { Avatar, AvatarFallback } from "@/components/ui/avatar"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuGroup,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuRadioGroup,
  DropdownMenuRadioItem,
  DropdownMenuSeparator,
  DropdownMenuSub,
  DropdownMenuSubContent,
  DropdownMenuSubTrigger,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu"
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
  SidebarRail,
  useSidebar,
} from "@/components/ui/sidebar"
import { initials } from "@/lib/format"
import { PANELS, PERSONAS, ROLE_LABELS, useSession, type PanelId } from "@/lib/session"
import { tenantPath, userById } from "@/mocks/api"
import { MockBadge } from "@/components/common/mock-badge"

export function AppSidebar({ panel }: { panel: Exclude<PanelId, "vote"> }) {
  const { pathname } = useLocation()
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
                    </SidebarMenuItem>
                  )
                })}
              </SidebarMenu>
            </SidebarGroupContent>
          </SidebarGroup>
        ))}
      </SidebarContent>
      <SidebarFooter>
        <UserMenu />
      </SidebarFooter>
      <SidebarRail />
    </Sidebar>
  )
}

/** Brand block that doubles as the panel switcher; lists only the panels the user's roles allow. */
function PanelSwitcher({ current }: { current: PanelId }) {
  const { panels } = useSession()
  const navigate = useNavigate()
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
          <DropdownMenuContent
            className="min-w-64"
            align="start"
            side={isMobile ? "bottom" : "right"}
            sideOffset={4}
          >
            <DropdownMenuLabel className="text-xs text-muted-foreground">Panels</DropdownMenuLabel>
            {panels.map((p) => {
              const PIcon = PANEL_ICONS[p.id]
              return (
                <DropdownMenuItem key={p.id} onSelect={() => navigate(p.path)} className="gap-3 py-2">
                  <span className="flex size-8 items-center justify-center rounded-md border bg-background">
                    <PIcon className="size-4" />
                  </span>
                  <span className="grid flex-1 leading-tight">
                    <span className="font-medium">{p.name}</span>
                    <span className="text-xs text-muted-foreground">{p.description}</span>
                  </span>
                  {p.id === current && <Check className="size-4" />}
                </DropdownMenuItem>
              )
            })}
          </DropdownMenuContent>
        </DropdownMenu>
      </SidebarMenuItem>
    </SidebarMenu>
  )
}

/** The organization the user acts in (PRD VH-TA-008): their tenant and where they hold roles. */
function OrgSwitcher() {
  const { organizations, organization, setOrganization } = useSession()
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
          <DropdownMenuContent className="min-w-60" align="start" side={isMobile ? "bottom" : "right"} sideOffset={4}>
            <DropdownMenuLabel className="text-xs text-muted-foreground">Act in organization</DropdownMenuLabel>
            {organizations.map((t) => (
              <DropdownMenuItem key={t.id} onSelect={() => setOrganization(t.id)} className="gap-2">
                {t.parentId && t.kind === "faculty" ? (
                  <GitBranch className="size-4 text-muted-foreground" />
                ) : (
                  <Building2 className="size-4 text-muted-foreground" />
                )}
                <span className="flex-1">{t.name}</span>
                {t.id === organization.id && <Check className="size-4" />}
              </DropdownMenuItem>
            ))}
          </DropdownMenuContent>
        </DropdownMenu>
      </SidebarMenuItem>
    </SidebarMenu>
  )
}

function UserMenu() {
  const { user, roles, switchUser } = useSession()
  const { theme, setTheme } = useTheme()
  const { isMobile } = useSidebar()
  const navigate = useNavigate()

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
          <DropdownMenuContent className="min-w-64" side={isMobile ? "bottom" : "right"} align="end" sideOffset={4}>
            <DropdownMenuLabel className="font-normal">
              <div className="grid text-sm leading-tight">
                <span className="font-medium">{user.name}</span>
                <span className="text-xs text-muted-foreground">{roles.map((r) => ROLE_LABELS[r]).join(" · ")}</span>
              </div>
            </DropdownMenuLabel>
            <DropdownMenuSeparator />
            <DropdownMenuGroup>
              {PERSONAS.length > 0 && <DropdownMenuSub>
                <DropdownMenuSubTrigger className="gap-2">
                  <UserCog className="size-4" />
                  Demo persona
                  <MockBadge compact className="ml-auto" />
                </DropdownMenuSubTrigger>
                <DropdownMenuSubContent className="min-w-64">
                  <DropdownMenuLabel className="text-xs text-muted-foreground">
                    Stands in for Keycloak sign-in
                  </DropdownMenuLabel>
                  <DropdownMenuRadioGroup
                    value={user.id}
                    onValueChange={(id) => {
                      switchUser(id)
                      navigate("/")
                    }}
                  >
                    {PERSONAS.map((id) => {
                      const u = userById(id)
                      if (!u) return null
                      return (
                        <DropdownMenuRadioItem key={id} value={id}>
                          <span className="grid leading-tight">
                            <span>{u.name}</span>
                            <span className="text-xs text-muted-foreground">
                              {[...new Set(u.roles.map((r) => ROLE_LABELS[r.role]))].join(", ")}
                            </span>
                          </span>
                        </DropdownMenuRadioItem>
                      )
                    })}
                  </DropdownMenuRadioGroup>
                </DropdownMenuSubContent>
              </DropdownMenuSub>}
              <DropdownMenuSub>
                <DropdownMenuSubTrigger className="gap-2">
                  {theme === "dark" ? <Moon className="size-4" /> : theme === "light" ? <Sun className="size-4" /> : <Monitor className="size-4" />}
                  Theme
                </DropdownMenuSubTrigger>
                <DropdownMenuSubContent>
                  <DropdownMenuRadioGroup value={theme} onValueChange={setTheme}>
                    <DropdownMenuRadioItem value="light">Light</DropdownMenuRadioItem>
                    <DropdownMenuRadioItem value="dark">Dark</DropdownMenuRadioItem>
                    <DropdownMenuRadioItem value="system">System</DropdownMenuRadioItem>
                  </DropdownMenuRadioGroup>
                </DropdownMenuSubContent>
              </DropdownMenuSub>
            </DropdownMenuGroup>
            <DropdownMenuSeparator />
            <DropdownMenuItem className="gap-2" disabled={isMock("access")} onSelect={() => void signOut()}>
              <LogOut className="size-4" />
              Sign out
            </DropdownMenuItem>
          </DropdownMenuContent>
        </DropdownMenu>
      </SidebarMenuItem>
    </SidebarMenu>
  )
}
