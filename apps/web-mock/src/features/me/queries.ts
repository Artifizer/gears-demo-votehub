import { useQuery } from "@tanstack/react-query"

import { voterElections } from "@/api/elections"
import { useSession } from "@/lib/session"
import { api } from "@/mocks/api"

export function useMyElections() {
  const { user } = useSession()
  return useQuery({ queryKey: ["me", user.id, "elections"], queryFn: () => voterElections.mine(user.id) })
}

export function useMyParticipations() {
  const { user } = useSession()
  return useQuery({ queryKey: ["me", user.id, "participations"], queryFn: () => api.myParticipations(user.id) })
}

export function useMyResults() {
  const { user } = useSession()
  return useQuery({ queryKey: ["me", user.id, "results"], queryFn: () => api.myResults(user.id) })
}

export function useMyGroups() {
  const { user } = useSession()
  return useQuery({ queryKey: ["me", user.id, "groups"], queryFn: () => api.groups(user.groupIds) })
}
