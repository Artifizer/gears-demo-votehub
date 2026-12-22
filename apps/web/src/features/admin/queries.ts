import { useQuery } from "@tanstack/react-query"

import { adminApi } from "@/api/admin"
import { mocked, mocks } from "@/api/mock"
import { HAS_AUDIT, isLive } from "@/api/mode"
import { ballotsPerDay, staffResults } from "@/api/results"
import type { Election } from "@/api/types"

import { useAdminContext } from "./common"

export function useElections() {
  const { org, user } = useAdminContext()
  return useQuery({ queryKey: ["admin", "elections", org.id, user.id], queryFn: () => adminApi.elections(org.id, user.id) })
}

export function useElection(id: string) {
  return useQuery({ queryKey: ["admin", "election", id], queryFn: () => adminApi.election(id), enabled: id !== "" })
}

/** Results for those who run the election; asked again until the ballots are counted. */
export function useStaffResults({ id, status }: Election) {
  return useQuery({
    queryKey: ["admin", "results", id, status],
    queryFn: () => staffResults(id),
    enabled: isLive("results") && status !== "draft" && status !== "scheduled",
    refetchInterval: (query) => (status === "closed" && query.state.data?.reconciliation?.status !== "matched" ? 1000 : false),
  })
}

/** Ballots per day of the last 30 days. */
export function useBallotsPerDay() {
  return useQuery({
    queryKey: ["admin", "ballots-per-day"],
    queryFn: () => (mocks && !isLive("results") ? Promise.resolve(mocks.ballotsPerDay) : ballotsPerDay()),
  })
}

export function useCollections() {
  const { org } = useAdminContext()
  return useQuery({ queryKey: ["admin", "collections", org.id], queryFn: () => adminApi.collections(org.id) })
}

export function useDirectory() {
  const { org } = useAdminContext()
  return useQuery({ queryKey: ["admin", "users", org.id], queryFn: () => adminApi.users(org.id) })
}

export function useGroups() {
  const { org } = useAdminContext()
  return useQuery({ queryKey: ["admin", "groups", org.id], queryFn: () => adminApi.groups(org.id) })
}

export function useRoleAssignments() {
  const { org } = useAdminContext()
  return useQuery({ queryKey: ["admin", "roles", org.id], queryFn: () => adminApi.roleAssignments(org.id) })
}

export function useLicense() {
  const { org } = useAdminContext()
  return useQuery({ queryKey: ["admin", "license", org.id], queryFn: () => adminApi.license(org.id) })
}

/** Sample records: the platform has no audit gear yet. */
export function useAudit() {
  const { org } = useAdminContext()
  return useQuery({ queryKey: ["admin", "audit", org.id], queryFn: () => mocked().auditOf(org.id), enabled: HAS_AUDIT })
}
