import { Bell, Search } from "lucide-react"
import { Navigate, Outlet, useLocation } from "react-router"

import { NAV } from "@/app/nav"
import { AppSidebar } from "@/components/layout/app-sidebar"
import { HeaderShell } from "@/components/layout/header-shell"
import { Button } from "@/components/ui/button"
import {
  Breadcrumb,
  BreadcrumbItem,
  BreadcrumbList,
  BreadcrumbPage,
  BreadcrumbSeparator,
} from "@/components/ui/breadcrumb"
import { Separator } from "@/components/ui/separator"
import { SidebarInset, SidebarProvider, SidebarTrigger } from "@/components/ui/sidebar"
import { Kbd } from "@/components/common/kbd"
import { PANELS, homePath, useSession, type PanelId } from "@/lib/session"
import { useSkin, useSkinAudience } from "@/skins/skin-provider"

/** Layout for /me, /admin and /product. The Voting panel has its own. */
export function AppShell({ panel }: { panel: Exclude<PanelId, "vote"> }) {
  const session = useSession()
  const { pathname } = useLocation()
  const { skin } = useSkin()
  useSkinAudience(panel === "me" ? "voter" : "admin")

  if (!session.can(panel)) return <Navigate to={homePath(session)} replace />

  // Only My VoteHub changes shell with the skin; the admin menus are too long for a header.
  if (panel === "me" && skin.shell === "header") return <HeaderShell panel={panel} />

  const page = NAV[panel]
    .flatMap((s) => s.items)
    .filter((i) => pathname === i.to || pathname.startsWith(i.to + "/"))
    .sort((a, b) => b.to.length - a.to.length)[0]

  return (
    <SidebarProvider>
      <AppSidebar panel={panel} />
      <SidebarInset className="min-w-0">
        <header className="sticky top-0 z-10 flex h-14 shrink-0 items-center gap-2 rounded-t-xl border-b bg-background/80 px-4 backdrop-blur">
          <SidebarTrigger className="-ml-1" />
          <Separator orientation="vertical" className="mr-2 self-center data-[orientation=vertical]:h-4" />
          <Breadcrumb>
            <BreadcrumbList>
              <BreadcrumbItem className="hidden md:block">{PANELS[panel].name}</BreadcrumbItem>
              {page && (
                <>
                  <BreadcrumbSeparator className="hidden md:block" />
                  <BreadcrumbItem>
                    <BreadcrumbPage>{page.title}</BreadcrumbPage>
                  </BreadcrumbItem>
                </>
              )}
            </BreadcrumbList>
          </Breadcrumb>
          <div className="ml-auto flex items-center gap-2">
            <Button variant="outline" size="sm" className="hidden w-56 justify-start text-muted-foreground md:flex">
              <Search />
              Search…
              <Kbd className="ml-auto">⌘K</Kbd>
            </Button>
            <Button variant="ghost" size="icon" aria-label="Notifications" className="relative">
              <Bell />
              <span className="absolute top-1.5 right-1.5 size-2 rounded-full bg-primary ring-2 ring-background" />
            </Button>
          </div>
        </header>
        <div className="mx-auto w-full max-w-6xl min-w-0 flex-1 p-4 md:p-8">
          <Outlet />
        </div>
      </SidebarInset>
    </SidebarProvider>
  )
}
