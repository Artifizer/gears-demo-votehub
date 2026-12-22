import { useQuery } from "@tanstack/react-query"

import { adminApi } from "@/api/admin"

import { useAdminContext } from "./common"

export function useElections() {
  const { org, user } = useAdminContext()
  return useQuery({ queryKey: ["admin", "elections", org.id, user.id], queryFn: () => adminApi.elections(org.id, user.id) })
}

export function useElection(id: string) {
  return useQuery({ queryKey: ["admin", "election", id], queryFn: () => adminApi.election(id) })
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

export function useAudit() {
  const { org } = useAdminContext()
  return useQuery({ queryKey: ["admin", "audit", org.id], queryFn: () => adminApi.audit(org.id) })
}
