import { ArrowRight, BookOpen, Info } from "lucide-react"
import { Link } from "react-router"

import { PageHeader } from "@/components/common/page-header"
import { Button } from "@/components/ui/button"
import { Card } from "@/components/ui/card"
import { PANELS, useSession } from "@/lib/session"

import { GUIDES, type GuideTopic } from "./content"

/** What the user can do in this panel, by category (VH-TA-014, VH-SA-012). */
export function GuidePage({ panel }: { panel: "admin" | "product" }) {
  const { roles } = useSession()
  const categories = GUIDES[panel]
    .map((c) => ({ ...c, topics: c.topics.filter((t) => !t.roles || t.roles.some((r) => roles.includes(r))) }))
    .filter((c) => c.topics.length > 0)

  return (
    <div className="space-y-8">
      <PageHeader title="Guide" description={`What you can do in ${PANELS[panel].name}, step by step.`} />
      {categories.map((c) => (
        <section key={c.title} aria-label={c.title} className="space-y-3">
          <h2 className="font-heading text-lg font-semibold tracking-tight">{c.title}</h2>
          <Card className="gap-0 divide-y py-0">
            {c.topics.map((t) => (
              <Topic key={t.title} topic={t} />
            ))}
          </Card>
        </section>
      ))}
    </div>
  )
}

function Topic({ topic: t }: { topic: GuideTopic }) {
  return (
    <article className="grid gap-x-8 gap-y-3 p-5 md:grid-cols-[17rem_1fr]">
      <div className="space-y-1">
        <h3 className="font-medium">{t.title}</h3>
        <p className="text-muted-foreground">{t.summary}</p>
        {t.to && (
          <Button variant="link" size="sm" asChild className="h-auto p-0 has-[>svg]:px-0">
            <Link to={t.to} aria-label={`Open page: ${t.title}`}>
              Open page <ArrowRight />
            </Link>
          </Button>
        )}
      </div>
      <div className="space-y-3">
        {t.steps && (
          <ol className="list-decimal space-y-1 pl-5 marker:text-muted-foreground">
            {t.steps.map((s) => (
              <li key={s}>{s}</li>
            ))}
          </ol>
        )}
        {t.points && (
          <ul className="list-disc space-y-1 pl-5 marker:text-muted-foreground">
            {t.points.map((p) => (
              <li key={p}>{p}</li>
            ))}
          </ul>
        )}
        {t.note && (
          <p className="flex items-start gap-2 text-muted-foreground">
            <Info className="mt-0.5 size-4 shrink-0" /> {t.note}
          </p>
        )}
      </div>
    </article>
  )
}

/** The way to the guide from a panel's overview. */
export function GuideLink({ panel }: { panel: "admin" | "product" }) {
  return (
    <Button variant="outline" asChild>
      <Link to={`${PANELS[panel].path}/guide`}>
        <BookOpen /> Read the guide
      </Link>
    </Button>
  )
}
