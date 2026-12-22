import { cn } from "@/lib/utils"

/** VoteHub mark: a ballot slot with a check, on the brand gradient. */
export function LogoMark({ className }: { className?: string }) {
  return (
    <span
      aria-hidden
      data-slot="logo-mark"
      className={cn(
        "flex size-8 shrink-0 items-center justify-center rounded-lg bg-gradient-to-br from-brand-from to-brand-to text-brand-foreground shadow-sm ring-1 ring-black/5",
        className,
      )}
    >
      <svg viewBox="0 0 24 24" className="size-[60%]" fill="none" stroke="currentColor" strokeWidth={2.2} strokeLinecap="round" strokeLinejoin="round">
        <path d="M4 14h16v5a1 1 0 0 1-1 1H5a1 1 0 0 1-1-1z" opacity={0.55} />
        <path d="m8.5 8.5 2.5 2.5 5-5.5" />
      </svg>
    </span>
  )
}

export function Logo({ className }: { className?: string }) {
  return (
    <span className={cn("flex items-center gap-2", className)}>
      <LogoMark />
      <span data-slot="logo-name" className="font-heading text-base font-semibold tracking-tight">VoteHub</span>
    </span>
  )
}
