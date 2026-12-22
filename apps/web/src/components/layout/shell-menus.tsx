// Contents of the shell's three menus. Every shell renders them behind its own triggers.

import { useQueryClient } from "@tanstack/react-query"
import { Building2, Check, GitBranch, LogOut, Palette, UserCog } from "lucide-react"
import type { ComponentProps } from "react"
import { useNavigate } from "react-router"

import { isMock } from "@/api/mode"
import { PANEL_ICONS } from "@/app/nav"
import { signInDemo, signOut, useAuth } from "@/auth/auth"
import { DEMO_ACCOUNTS, webConfig } from "@/auth/config"
import { MockBadge } from "@/components/common/mock-badge"
import {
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
} from "@/components/ui/dropdown-menu"
import { PERSONAS, ROLE_LABELS, useSession, type PanelId } from "@/lib/session"
import { MODES, useTheme } from "@/lib/theme"
import { userById } from "@/api/directory"
import type { SkinId } from "@/skins/registry"
import { useSkin } from "@/skins/skin-provider"

type Placement = Pick<ComponentProps<typeof DropdownMenuContent>, "side" | "align" | "sideOffset">

/** Lets the user try several skins or modes without reopening the menu. */
const keepOpen = (e: Event) => e.preventDefault()

/** Lists only the panels the user's roles allow. */
export function PanelMenu({ current, ...placement }: { current: PanelId } & Placement) {
  const { panels } = useSession()
  const navigate = useNavigate()
  return (
    <DropdownMenuContent className="min-w-64" {...placement}>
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
  )
}

/** The organization the user acts in (PRD VH-TA-008): their tenant and where they hold roles. */
export function OrgMenu(placement: Placement) {
  const { organizations, organization, setOrganization } = useSession()
  return (
    <DropdownMenuContent className="min-w-60" {...placement}>
      <DropdownMenuLabel className="text-xs text-muted-foreground">Act in organization</DropdownMenuLabel>
      {organizations.map((t) => (
        <DropdownMenuItem key={t.id} onSelect={() => setOrganization(t.id)} className="gap-2">
          {t.parentId && t.kind === "unit" ? (
            <GitBranch className="size-4 text-muted-foreground" />
          ) : (
            <Building2 className="size-4 text-muted-foreground" />
          )}
          <span className="flex-1">{t.name}</span>
          {t.id === organization.id && <Check className="size-4" />}
        </DropdownMenuItem>
      ))}
    </DropdownMenuContent>
  )
}

/** Acts as another demo user, where the deployment signs users in without a password (`make demo-switch`). */
function SwitchUser() {
  const auth = useAuth()
  const queries = useQueryClient()
  const navigate = useNavigate()
  if (isMock("access") || webConfig().sign_in !== "demo" || auth.status !== "signed-in") return null
  return (
    <DropdownMenuSub>
      <DropdownMenuSubTrigger className="gap-2">
        <UserCog className="size-4" />
        Switch user
      </DropdownMenuSubTrigger>
      <DropdownMenuSubContent className="min-w-64">
        <DropdownMenuLabel className="text-xs text-muted-foreground">Act as</DropdownMenuLabel>
        <DropdownMenuRadioGroup
          value={auth.account.username}
          onValueChange={(username) => {
            // Nothing the previous user has read may show for the next one.
            queries.clear()
            signInDemo(username)
            void navigate("/")
          }}
        >
          {DEMO_ACCOUNTS.map((a) => (
            <DropdownMenuRadioItem key={a.username} value={a.username}>
              <span className="grid leading-tight">
                <span>{a.name}</span>
                <span className="text-xs text-muted-foreground">{a.about}</span>
              </span>
            </DropdownMenuRadioItem>
          ))}
        </DropdownMenuRadioGroup>
      </DropdownMenuSubContent>
    </DropdownMenuSub>
  )
}

export function UserMenu(placement: Placement) {
  const { user, roles, switchUser } = useSession()
  const { theme, setTheme } = useTheme()
  const { skin, options, setSkin } = useSkin()
  const navigate = useNavigate()
  return (
    <DropdownMenuContent className="min-w-64" {...placement}>
      <DropdownMenuLabel className="font-normal">
        <div className="grid text-sm leading-tight">
          <span className="font-medium">{user.name}</span>
          <span className="text-xs text-muted-foreground">{roles.map((r) => ROLE_LABELS[r]).join(" · ")}</span>
        </div>
      </DropdownMenuLabel>
      <DropdownMenuSeparator />
      <DropdownMenuGroup>
        <SwitchUser />
        {PERSONAS.length > 0 && (
          <DropdownMenuSub>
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
          </DropdownMenuSub>
        )}
        <DropdownMenuSub>
          <DropdownMenuSubTrigger className="gap-2">
            <Palette className="size-4" />
            Appearance
          </DropdownMenuSubTrigger>
          <DropdownMenuSubContent className="min-w-48">
            <DropdownMenuLabel className="text-xs text-muted-foreground">Skin</DropdownMenuLabel>
            <DropdownMenuRadioGroup value={skin.id} onValueChange={(id) => setSkin(id as SkinId)}>
              {options.map((s) => (
                <DropdownMenuRadioItem key={s.id} value={s.id} onSelect={keepOpen}>
                  {s.name}
                </DropdownMenuRadioItem>
              ))}
            </DropdownMenuRadioGroup>
            <DropdownMenuSeparator />
            <DropdownMenuLabel className="text-xs text-muted-foreground">Mode</DropdownMenuLabel>
            <DropdownMenuRadioGroup value={theme} onValueChange={setTheme}>
              {MODES.map((m) => (
                <DropdownMenuRadioItem key={m.id} value={m.id} onSelect={keepOpen} className="gap-2">
                  <m.icon className="size-4 text-muted-foreground" />
                  {m.name}
                </DropdownMenuRadioItem>
              ))}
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
  )
}
