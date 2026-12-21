import { QueryClient, QueryClientProvider } from "@tanstack/react-query"
import { StrictMode } from "react"
import { createRoot } from "react-dom/client"
import { RouterProvider } from "react-router"

import { router } from "@/app/router"
import { Toaster } from "@/components/ui/sonner"
import { TooltipProvider } from "@/components/ui/tooltip"
import { startAuth } from "@/auth/auth"
import { loadConfig } from "@/auth/config"
import { ThemeProvider } from "@/lib/theme"
import { SkinProvider, preloadSkins } from "@/skins/skin-provider"

import "./index.css"
import "./skins/styles/base.css"

const queryClient = new QueryClient({
  defaultOptions: { queries: { staleTime: 30_000, refetchOnWindowFocus: false } },
})

const root = document.getElementById("root")
if (!root) throw new Error("#root is missing from index.html")

await loadConfig()
await startAuth()
await preloadSkins()

createRoot(root).render(
  <StrictMode>
    <ThemeProvider defaultTheme="light">
      <SkinProvider>
        <QueryClientProvider client={queryClient}>
          <TooltipProvider delayDuration={200}>
            <RouterProvider router={router} />
            <Toaster position="bottom-right" />
          </TooltipProvider>
        </QueryClientProvider>
      </SkinProvider>
    </ThemeProvider>
  </StrictMode>,
)
