// Fake live stream for open elections (DESIGN §13). In phase 7 `useLiveElection` reads
// `live-state` and the Event Broker SSE stream instead; the state shape stays: a `seq`,
// the turnout, a turnout series and, for open ballots only, per-option counts.

import { useSyncExternalStore } from "react"

import { elections } from "./data"
import type { Election } from "./types"

export interface LiveState {
  seq: number
  votedCount: number
  eligibleCount: number
  series: { t: number; voted: number }[]
  /** Open ballots only: question id → option id → count. Secret elections stream turnout only. */
  tallies?: Record<string, Record<string, number>>
}

const states = new Map<string, LiveState>()
const listeners = new Map<string, Set<() => void>>()
const MINUTE = 60_000

/** Deterministic share for an option, so tallies look plausible and stable. */
function weight(id: string) {
  let h = 0
  for (const c of id) h = (h * 31 + c.charCodeAt(0)) % 997
  return 0.5 + (h % 100) / 60
}

function initial(e: Election): LiveState {
  const points = 48
  const series = Array.from({ length: points }, (_, i) => ({
    t: Date.now() - (points - 1 - i) * 30 * MINUTE,
    voted: Math.round(e.votedCount * Math.pow((i + 1) / points, 0.75)),
  }))
  let tallies: LiveState["tallies"]
  if (e.secrecy === "open") {
    tallies = {}
    for (const q of e.questions) {
      const total = q.options.reduce((s, o) => s + weight(o.id), 0)
      const picks = q.method === "multiple" ? Math.min(q.maxChoices ?? 2, 2) : 1
      tallies[q.id] = Object.fromEntries(q.options.map((o) => [o.id, Math.round((e.votedCount * picks * weight(o.id)) / total)]))
    }
  }
  return { seq: 1, votedCount: e.votedCount, eligibleCount: e.eligibleCount, series, tallies }
}

function get(id: string): LiveState | undefined {
  if (!states.has(id)) {
    const e = elections.find((x) => x.id === id)
    if (!e) return undefined
    states.set(id, initial(e))
  }
  return states.get(id)
}

function tick() {
  for (const [id, set] of listeners) {
    if (set.size === 0) continue
    const e = elections.find((x) => x.id === id)
    const s = states.get(id)
    if (!e || !s || e.status !== "open") continue
    const cap = Math.min(e.eligibleCount, e.voterLimit ?? Infinity)
    const room = cap - s.votedCount
    const add = Math.min(room, Math.floor(Math.random() * 4))
    if (add === 0) continue
    const tallies = s.tallies && structuredClone(s.tallies)
    if (tallies) {
      for (const q of e.questions) {
        for (let i = 0; i < add; i++) {
          const opts = q.options
          const pick = opts[Math.floor(Math.random() * opts.length)]
          tallies[q.id][pick.id] += 1
        }
      }
    }
    e.votedCount = s.votedCount + add
    const next: LiveState = {
      ...s,
      seq: s.seq + 1,
      votedCount: e.votedCount,
      series: [...s.series.slice(-95), { t: Date.now(), voted: e.votedCount }],
      tallies,
    }
    states.set(id, next)
    set.forEach((l) => l())
  }
}

setInterval(tick, 2000)

function subscribe(id: string, cb: () => void) {
  if (!listeners.has(id)) listeners.set(id, new Set())
  listeners.get(id)?.add(cb)
  return () => {
    listeners.get(id)?.delete(cb)
  }
}

/** Live turnout and tallies for one election; re-renders on every stream update. */
export function useLiveElection(id: string): LiveState | undefined {
  return useSyncExternalStore(
    (cb) => subscribe(id, cb),
    () => get(id),
  )
}

/** The current state without subscribing (used by the mock Results Engine on release). */
export const liveSnapshot = get
