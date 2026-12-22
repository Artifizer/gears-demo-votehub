import type { ReactNode } from "react"
import ReactMarkdown, { type Components } from "react-markdown"
import remarkGfm from "remark-gfm"

import { cn } from "@/lib/utils"

const PLUGINS = [remarkGfm]

/** Headings start below the page's own h1 and h2, so the outline stays in order. */
const heading = (Tag: "h3" | "h4" | "h5") =>
  function Heading({ children }: { children?: ReactNode }) {
    return <Tag className="mt-4 font-heading font-semibold text-foreground first:mt-0">{children}</Tag>
  }

function External({ href, children }: { href?: string; children?: ReactNode }) {
  // react-markdown empties addresses with an unsafe scheme, such as javascript:.
  if (!href) return <>{children}</>
  return (
    <a
      href={href}
      target="_blank"
      rel="noopener noreferrer nofollow"
      className="font-medium text-primary underline underline-offset-2 hover:no-underline"
    >
      {children}
    </a>
  )
}

const COMPONENTS: Components = {
  h1: heading("h3"),
  h2: heading("h4"),
  h3: heading("h5"),
  h4: heading("h5"),
  h5: heading("h5"),
  h6: heading("h5"),
  a: ({ href, children }) => <External href={href}>{children}</External>,
  // An image from another site would tell that site who opened the ballot: it becomes a link.
  img: ({ src, alt }) => <External href={typeof src === "string" ? src : undefined}>{alt || "Image"}</External>,
  p: ({ children }) => <p className="leading-relaxed">{children}</p>,
  ul: ({ children }) => <ul className="list-disc space-y-1 pl-5">{children}</ul>,
  ol: ({ children, start }) => (
    <ol start={start} className="list-decimal space-y-1 pl-5">
      {children}
    </ol>
  ),
  blockquote: ({ children }) => <blockquote className="border-l-2 pl-3 text-muted-foreground">{children}</blockquote>,
  code: ({ children }) => <code className="rounded bg-muted px-1 py-0.5 font-mono text-[0.9em]">{children}</code>,
  pre: ({ children }) => <pre className="overflow-x-auto rounded-lg bg-muted p-3 [&>code]:p-0">{children}</pre>,
  hr: () => <hr className="border-border" />,
  table: ({ children }) => (
    <div className="overflow-x-auto">
      <table className="w-full border-collapse text-left">{children}</table>
    </div>
  ),
  th: ({ children, style }) => (
    <th style={style} className="border-b px-2 py-1.5 font-semibold">
      {children}
    </th>
  ),
  td: ({ children, style }) => (
    <td style={style} className="border-b px-2 py-1.5 align-top">
      {children}
    </td>
  ),
}

/**
 * Markdown written by a manager, shown to voters. Raw HTML is not interpreted, nothing is
 * loaded from other sites, and links open in a new tab.
 */
export function Markdown({ children, className }: { children: string; className?: string }) {
  return (
    <div data-slot="markdown" className={cn("space-y-3 text-sm break-words", className)}>
      <ReactMarkdown remarkPlugins={PLUGINS} components={COMPONENTS}>
        {children}
      </ReactMarkdown>
    </div>
  )
}
