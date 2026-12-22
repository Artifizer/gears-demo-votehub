const rtf = new Intl.RelativeTimeFormat(undefined, { numeric: "auto" })
const UNITS: [Intl.RelativeTimeFormatUnit, number][] = [
  ["day", 86_400_000],
  ["hour", 3_600_000],
  ["minute", 60_000],
]

/** "in 2 days", "3 hours ago". */
export function relativeTime(iso: string, now = Date.now()): string {
  const diff = new Date(iso).getTime() - now
  for (const [unit, ms] of UNITS) {
    if (Math.abs(diff) >= ms) return rtf.format(Math.round(diff / ms), unit)
  }
  return rtf.format(Math.round(diff / 1000), "second")
}

export function dateTime(iso: string): string {
  return new Intl.DateTimeFormat(undefined, { dateStyle: "medium", timeStyle: "short" }).format(new Date(iso))
}

export function date(iso: string): string {
  return new Intl.DateTimeFormat(undefined, { dateStyle: "medium" }).format(new Date(iso))
}

/** When something happened that is known by the time or only by the day (`2027-01-31`). */
export function timeOrDay(iso: string): string {
  return iso.length > 10 ? dateTime(iso) : date(`${iso}T00:00`)
}

export function number(n: number): string {
  return new Intl.NumberFormat().format(n)
}

/** The localized parts of a percentage, for text that styles the sign apart from the number. */
export function percentParts(part: number, whole: number, digits = 0): Intl.NumberFormatPart[] {
  const format = new Intl.NumberFormat(undefined, { style: "percent", maximumFractionDigits: digits })
  return format.formatToParts(whole === 0 ? 0 : part / whole)
}

export function percent(part: number, whole: number, digits = 0): string {
  return percentParts(part, whole, digits)
    .map((p) => p.value)
    .join("")
}

export function initials(name: string): string {
  return name
    .split(/\s+/)
    .slice(0, 2)
    .map((p) => p[0]?.toUpperCase() ?? "")
    .join("")
}
