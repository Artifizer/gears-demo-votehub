import {
  BarChart3,
  Building2,
  CreditCard,
  FolderKanban,
  Gauge,
  History,
  Home,
  Inbox,
  Landmark,
  ScrollText,
  ShieldCheck,
  Trophy,
  UserCircle,
  Users,
  UsersRound,
  Vote,
  Webhook,
  type LucideIcon,
} from "lucide-react"

import type { PanelId } from "@/lib/session"
import type { Role } from "@/mocks/types"

export interface NavItem {
  title: string
  /** Shorter label for skins whose navigation has little room. */
  short?: string
  to: string
  icon: LucideIcon
  /** Roles that see this item; any role of the panel when omitted (PRD §5.3). */
  roles?: Role[]
}

export interface NavSection {
  label?: string
  items: NavItem[]
}

export const NAV: Record<Exclude<PanelId, "vote">, NavSection[]> = {
  me: [
    {
      items: [
        { title: "For you", to: "/me", icon: Inbox },
        { title: "My votes", to: "/me/votes", icon: Vote },
        { title: "Results", to: "/me/results", icon: Trophy },
      ],
    },
    {
      label: "Account",
      items: [
        { title: "Organization & roles", short: "My org", to: "/me/organization", icon: Building2 },
        { title: "Profile", to: "/me/profile", icon: UserCircle },
      ],
    },
  ],
  admin: [
    {
      items: [
        { title: "Overview", to: "/admin", icon: Gauge },
        { title: "Elections", to: "/admin/elections", icon: Vote },
        { roles: ["tenant_admin"], title: "Collections", to: "/admin/collections", icon: FolderKanban },
      ],
    },
    {
      label: "Organization",
      items: [
        { roles: ["tenant_admin"], title: "Users", to: "/admin/users", icon: Users },
        { roles: ["tenant_admin"], title: "Groups", to: "/admin/groups", icon: UsersRound },
        { roles: ["tenant_admin"], title: "Faculties", to: "/admin/faculties", icon: Landmark },
        { roles: ["tenant_admin"], title: "Role assignments", to: "/admin/roles", icon: ShieldCheck },
      ],
    },
    {
      label: "Settings",
      items: [
        { roles: ["tenant_admin"], title: "License & usage", to: "/admin/license", icon: CreditCard },
        { roles: ["tenant_admin", "auditor"], title: "Webhooks", to: "/admin/webhooks", icon: Webhook },
        { roles: ["tenant_admin", "auditor"], title: "Audit", to: "/admin/audit", icon: History },
      ],
    },
  ],
  product: [
    { items: [{ title: "Overview", to: "/product", icon: BarChart3 }] },
    {
      label: "Resources",
      items: [
        { title: "Tenants", to: "/product/tenants", icon: Building2 },
        { title: "Users", to: "/product/users", icon: Users },
        { title: "Elections", to: "/product/elections", icon: Vote },
        { title: "Collections", to: "/product/collections", icon: FolderKanban },
        { title: "Licenses", to: "/product/licenses", icon: CreditCard },
        { title: "Webhooks", to: "/product/webhooks", icon: Webhook },
      ],
    },
    { label: "Operations", items: [{ title: "Audit", to: "/product/audit", icon: ScrollText }] },
  ],
}

export const PANEL_ICONS: Record<PanelId, LucideIcon> = {
  me: Home,
  vote: Vote,
  admin: Gauge,
  product: Landmark,
}
