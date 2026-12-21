import type { ReactNode } from "react"

import { Logo } from "@/components/brand/logo"
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card"

/** The page around sign-in and sign-up. */
export function AuthLayout({ title, description, children, footer }: { title: string; description?: ReactNode; children?: ReactNode; footer?: ReactNode }) {
  return (
    <main className="flex min-h-svh flex-col items-center justify-center gap-6 bg-muted/40 p-4 md:p-8">
      <Logo />
      <Card className="w-full max-w-md">
        <CardHeader>
          <CardTitle>
            <h1 className="font-heading text-xl font-semibold tracking-tight">{title}</h1>
          </CardTitle>
          {description && <CardDescription>{description}</CardDescription>}
        </CardHeader>
        {children && <CardContent className="space-y-4">{children}</CardContent>}
      </Card>
      {footer && <p className="text-sm text-muted-foreground">{footer}</p>}
    </main>
  )
}
