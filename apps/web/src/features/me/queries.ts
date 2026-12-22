import { useQuery } from "@tanstack/react-query"

import { ballots } from "@/api/ballots"
import { voterElections } from "@/api/elections"
import { useConnected } from "@/api/live"
import { isLive } from "@/api/mode"
import { resultOf } from "@/api/results"
import { useSession } from "@/lib/session"
import type { Election } from "@/api/types"
import { groupById } from "@/api/directory"

export function useMyElections() {
  const { user } = useSession()
  return useQuery({ queryKey: ["me", user.id, "elections"], queryFn: () => voterElections.mine(user.id) })
}

export function useMyParticipations() {
  const { user } = useSession()
  return useQuery({ queryKey: ["me", user.id, "participations"], queryFn: () => ballots.mine(user.id) })
}

export function useMyResults() {
  const { user } = useSession()
  return useQuery({ queryKey: ["me", user.id, "results"], queryFn: () => ballots.results(user.id) })
}

/** Open elections whose results the user may follow. */
export function useFollowedElections() {
  const { user } = useSession()
  return useQuery({ queryKey: ["me", user.id, "followed"], queryFn: () => ballots.followed(user.id), enabled: isLive("results") })
}

/** The results so far; an event of the election reads them again. */
export function useLiveResult(election: Election) {
  const { user } = useSession()
  const isConnected = useConnected()
  return useQuery({
    queryKey: ["me", user.id, "live-result", election.id],
    queryFn: async () => (await resultOf(election.id)) ?? null,
    refetchInterval: isConnected ? false : 5_000,
    retry: false,
  })
}

export function useMyGroups() {
  const { user } = useSession()
  return useQuery({ queryKey: ["me", user.id, "groups"], queryFn: () => user.groupIds.flatMap((id) => groupById(id) ?? []) })
}
