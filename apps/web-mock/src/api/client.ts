// The typed API client: paths and shapes come from the server's OpenAPI document
// (`npm run api:types`), errors are RFC 9457 problems, the token is the signed-in user's.

import createClient from "openapi-fetch"

import { accessToken, sessionRejected } from "@/auth/auth"
import { ApiError } from "@/mocks/api"

import type { components, paths } from "./schema"

export type Schemas = components["schemas"]

export const client = createClient<paths>({ baseUrl: "/cf" })

client.use({
  async onRequest({ request }) {
    const token = await accessToken()
    if (token) request.headers.set("authorization", `Bearer ${token}`)
    return request
  },
  onResponse({ request, response }) {
    const token = request.headers.get("authorization")?.replace(/^Bearer /, "")
    if (response.status === 401 && token) void sessionRejected(token)
  },
})

interface Problem {
  title?: string
  detail?: string
  context?: { field_violations?: { field?: string; description?: string }[] }
}

/** A failed call, with the fields the server refused. */
export class ProblemError extends ApiError {
  readonly fields: Record<string, string>
  constructor(status: number, problem: Problem | undefined) {
    const violations = problem?.context?.field_violations ?? []
    const first = violations[0]?.description
    super(status, first ?? problem?.detail ?? problem?.title ?? `The request failed (HTTP ${status})`)
    this.fields = Object.fromEntries(violations.flatMap((v) => (v.field ? [[v.field, v.description ?? ""]] : [])))
  }
}

/** The data of a call, or a thrown {@link ProblemError}. */
export async function call<T>(request: Promise<{ data?: T; error?: unknown; response: Response }>): Promise<T> {
  const { data, error, response } = await request
  if (!response.ok) throw new ProblemError(response.status, error as Problem | undefined)
  return data as T
}

/** Every item of a paged list. */
export async function all<T>(
  page: (cursor: string | undefined) => Promise<{ data?: { items: T[]; page_info: { next_cursor?: string | null } }; error?: unknown; response: Response }>,
): Promise<T[]> {
  const items: T[] = []
  let cursor: string | undefined
  do {
    const next = await call(page(cursor))
    items.push(...next.items)
    cursor = next.page_info.next_cursor ?? undefined
  } while (cursor)
  return items
}

type Page<T> = { items: T[]; next_cursor?: string | null }

/** Every item of a list paged the way VoteHub's gears do it. */
export async function pages<T>(page: (cursor: string | undefined) => Promise<{ data?: Page<T>; error?: unknown; response: Response }>): Promise<T[]> {
  const items: T[] = []
  let cursor: string | undefined
  do {
    const next = await call(page(cursor))
    items.push(...next.items)
    cursor = next.next_cursor ?? undefined
  } while (cursor)
  return items
}
