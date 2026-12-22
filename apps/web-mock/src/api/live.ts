// Live figures of an election: read once, then kept up to date by the events of the Event
// Broker (./stream). While the stream is down they are asked for every few seconds.

import { useQuery, useQueryClient, type QueryClient } from "@tanstack/react-query"
import { useEffect, useSyncExternalStore } from "react"

import { useLiveElection as useMockedElection, type LiveState } from "@/mocks/live"
import { tenantPath } from "@/mocks/api"
import type { Election, Role, User } from "@/mocks/types"

import {
  INVITATIONS_TOPIC,
  INVITED,
  LIVE_TOPIC,
  OUTCOMES_TOPIC,
  PUBLIC_TALLY_UPDATED,
  RELEASED_TO_VOTER,
  TALLY_UPDATED,
  TURNOUT_UPDATED,
} from "./gts"
import { isLive } from "./mode"
import { liveState } from "./results"
import { listen, type Interests, type LiveEvent } from "./stream"

/** How often figures are asked for while no stream delivers them. */
const FALLBACK = 5_000
/** A voter's results are read again at most this often. */
const REREAD = 1_000
/** A hidden tab keeps its stream this long: browsers allow few connections per server. */
const HIDDEN = 30_000

const STAFF: Role[] = ["tenant_admin", "election_manager", "observer"]
const PRODUCT: Role[] = ["product_admin", "product_support"]

/** The event types the roles allow; asking for another one refuses the whole subscription. */
export function interestsOf(roles: Role[]): Interests {
  const figures = [
    ...(roles.some((r) => STAFF.includes(r)) ? [TURNOUT_UPDATED, TALLY_UPDATED] : []),
    ...(roles.includes("voter") ? [PUBLIC_TALLY_UPDATED] : []),
  ]
  return [
    ...(figures.length ? [{ topic: LIVE_TOPIC, types: figures }] : []),
    { topic: INVITATIONS_TOPIC, types: [INVITED] },
    { topic: OUTCOMES_TOPIC, types: [RELEASED_TO_VOTER] },
  ]
}

let connected = false
/** Whether the stream was asked for turnout and tallies. */
let figures = false
const watchers = new Set<() => void>()
function setConnected(now: boolean) {
  if (connected === now) return
  connected = now
  watchers.forEach((watcher) => watcher())
}
const watch = (watcher: () => void) => {
  watchers.add(watcher)
  return () => watchers.delete(watcher)
}

/** Whether events arrive in this tab. */
export const useConnected = () => useSyncExternalStore(watch, () => connected)

/** Whether figures for those who run an election arrive in this tab. */
const useFigures = () => useSyncExternalStore(watch, () => connected && figures)

type Tallies = { question_id: string; counts: Record<string, number> }[]

/** The figures after an event; older ones change nothing. */
export function applied(state: LiveState, { type, data }: LiveEvent): LiveState {
  const seq = data.seq ?? 0
  if (seq < state.seq) return state
  if (type === TURNOUT_UPDATED) {
    const votedCount = data.accepted as number
    const series = [...state.series]
    // A line needs a start: nobody had voted yet.
    if (series.length === 0) series.push({ t: Date.now() - 1, voted: state.votedCount })
    if (votedCount !== state.votedCount) series.push({ t: Date.now(), voted: votedCount })
    return { ...state, seq, votedCount, eligibleCount: data.eligible as number, series }
  }
  if (type === TALLY_UPDATED)
    return { ...state, seq, tallies: Object.fromEntries((data.tallies as Tallies).map((t) => [t.question_id, t.counts])) }
  return state
}

function onEvent(queries: QueryClient, userId: string, event: LiveEvent, reread: (electionId: string) => void) {
  const id = event.data.election_id
  switch (event.type) {
    case TURNOUT_UPDATED:
    case TALLY_UPDATED:
      queries.setQueriesData<LiveState | null>({ queryKey: ["admin", "live", id] }, (state) => state && applied(state, event))
      break
    case PUBLIC_TALLY_UPDATED:
      reread(id)
      break
    case INVITED:
    case RELEASED_TO_VOTER:
      void queries.invalidateQueries({ queryKey: ["me", userId] })
  }
}

/** Calls `run` for a key at once, then at most once per interval and always after the last call. */
function throttled(run: (key: string) => void, interval: number): (key: string) => void {
  const waiting = new Map<string, boolean>()
  const fire = (key: string) => {
    run(key)
    waiting.set(key, false)
    setTimeout(() => {
      const again = waiting.get(key)
      waiting.delete(key)
      if (again) fire(key)
    }, interval)
  }
  return (key) => {
    if (waiting.has(key)) waiting.set(key, true)
    else fire(key)
  }
}

let shown = true

/** Whether the tab is on screen, or was a moment ago. */
function useShown(): boolean {
  return useSyncExternalStore(
    (changed) => {
      let timer: number | undefined
      const onChange = () => {
        window.clearTimeout(timer)
        const show = (now: boolean) => {
          shown = now
          changed()
        }
        if (document.visibilityState === "hidden") timer = window.setTimeout(() => show(false), HIDDEN)
        else show(true)
      }
      document.addEventListener("visibilitychange", onChange)
      return () => {
        window.clearTimeout(timer)
        document.removeEventListener("visibilitychange", onChange)
      }
    },
    () => shown,
  )
}

/** Keeps the figures, invitations and releases on the screens of the user up to date. */
export function useLiveUpdates(user: User): void {
  const queries = useQueryClient()
  const isShown = useShown()
  const roles = [...new Set(user.roles.map((r) => r.role))]
  // Events do not say which collection they are about, so a manager limited to some hears
  // none and asks for the figures instead.
  const hears = [...new Set(user.roles.filter((r) => !r.collectionIds).map((r) => r.role))]
  const isProductOnly = roles.length > 0 && roles.every((r) => PRODUCT.includes(r))
  const enabled = isLive("results") && isShown && !isProductOnly
  // Everything below the organization, also when the user belongs to one of its faculties.
  const organization = tenantPath(user.tenantId).find((t) => t.kind !== "root")?.id ?? user.tenantId
  const wanted = JSON.stringify(interestsOf(hears))
  useEffect(() => {
    if (!enabled) return
    const reread = throttled((id) => void queries.invalidateQueries({ queryKey: ["me", user.id, "live-result", id] }), REREAD)
    const stop = listen(organization, JSON.parse(wanted) as Interests, {
      onConnected: () => {
        figures = wanted.includes(TURNOUT_UPDATED)
        setConnected(true)
        void queries.invalidateQueries({ queryKey: ["admin", "live"] })
        void queries.invalidateQueries({ queryKey: ["me", user.id] })
      },
      onEvent: (event) => onEvent(queries, user.id, event, reread),
      onLost: () => setConnected(false),
    })
    return stop
  }, [enabled, organization, queries, user.id, wanted])
}

function useStreamedElection({ id, status }: Election): LiveState | undefined {
  const queries = useQueryClient()
  const isConnected = useFigures()
  const isOpen = status === "open"
  const queryKey = ["admin", "live", id, status]
  const state = useQuery({
    queryKey,
    queryFn: async () => {
      const read = await liveState(id, isOpen)
      // Events that arrived while the answer was under way are newer.
      const known = queries.getQueryData<LiveState | null>(queryKey)
      return read && known && known.seq > read.seq ? known : read
    },
    enabled: status !== "draft" && status !== "scheduled",
    refetchInterval: (query) => {
      // Results Engine hears of an opening a moment after the manager.
      if (query.state.data === null) return 1_000
      return isOpen && !isConnected ? FALLBACK : false
    },
    retry: false,
  })
  return state.data ?? undefined
}

/** Turnout and, for open ballots, tallies of one election. */
export const useLiveElection: (election: Election) => LiveState | undefined = isLive("results")
  ? useStreamedElection
  : (election) => useMockedElection(election.id)
