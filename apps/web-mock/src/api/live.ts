// Live figures of an election. They are asked for every two seconds; the Event Broker
// stream (DESIGN §8) replaces the asking, not the shape.

import { useQuery } from "@tanstack/react-query"

import { useLiveElection as useMockedElection, type LiveState } from "@/mocks/live"
import type { Election } from "@/mocks/types"

import { isLive } from "./mode"
import { liveState } from "./results"

const EVERY = 2000

function usePolledElection({ id, status }: Election): LiveState | undefined {
  const isOpen = status === "open"
  const state = useQuery({
    queryKey: ["admin", "live", id, status],
    queryFn: () => liveState(id, isOpen),
    enabled: status !== "draft" && status !== "scheduled",
    refetchInterval: isOpen ? EVERY : false,
    retry: false,
  })
  return state.data ?? undefined
}

/** Turnout and, for open ballots, tallies of one election. */
export const useLiveElection: (election: Election) => LiveState | undefined = isLive("results")
  ? usePolledElection
  : (election) => useMockedElection(election.id)
