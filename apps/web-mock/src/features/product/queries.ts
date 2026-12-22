import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query"
import { toast } from "sonner"

import { useSession } from "@/lib/session"
import { productApi } from "@/api/product"
import { type ResourceKey } from "@/mocks/product-api"

export const useResourceList = (resource: ResourceKey) =>
  useQuery({ queryKey: ["product", resource], queryFn: () => productApi.list(resource) })

export const useResource = (resource: ResourceKey, id: string) =>
  useQuery({ queryKey: ["product", resource, id], queryFn: () => productApi.get(resource, id) })

export const useProductOverview = () => useQuery({ queryKey: ["product", "overview"], queryFn: productApi.overview })
/** The changes of one resource. */
export const useResourceHistory = (resource: ResourceKey, id: string) =>
  useQuery({ queryKey: ["product", "history", resource, id], queryFn: () => productApi.history(resource, id) })

export const useProductAudit = () => useQuery({ queryKey: ["product", "audit"], queryFn: productApi.audit })

/** Product admins write; product support reads (PRD §4, VH-SA-005). */
export function useCanWrite() {
  return useSession().roles.includes("product_admin")
}

export function useProductMutation<T>(fn: (actorId: string, args: T) => Promise<void>, success: string) {
  const qc = useQueryClient()
  const { user } = useSession()
  return useMutation({
    mutationFn: (args: T) => fn(user.id, args),
    onSuccess: () => {
      // Product edits can change what every panel shows.
      void qc.invalidateQueries()
      toast.success(success)
    },
    onError: (e: Error) => toast.error(e.message),
  })
}
