// Election Manager in the shapes the screens use: definitions, lifecycle, eligibility.
// Ballots and results belong to other gears: here nobody has voted yet.

import { subtree, type AdminApi, type ElectionInput } from "@/mocks/admin-api"
import { ApiError, api as mockApi } from "@/mocks/api"
import type { Election, Question, VotingMethod, VotingView } from "@/mocks/types"

import { call, client, type Schemas } from "./client"
import { VOTING_METHOD } from "./gts"
import { isLive } from "./mode"

type Page<T> = { items: T[]; next_cursor?: string | null }

/** Every item of a list paged the way VoteHub's gears do it. */
async function pages<T>(page: (cursor: string | undefined) => Promise<{ data?: Page<T>; error?: unknown; response: Response }>): Promise<T[]> {
  const items: T[] = []
  let cursor: string | undefined
  do {
    const next = await call(page(cursor))
    items.push(...next.items)
    cursor = next.next_cursor ?? undefined
  } while (cursor)
  return items
}

type Config = { max_choices?: number; scale_max?: number } | null

function toQuestion(q: Schemas["Question"]): Question {
  const known = (Object.keys(VOTING_METHOD) as VotingMethod[]).find((m) => VOTING_METHOD[m] === q.method_type)
  if (!known) throw new Error(`Unknown voting method ${q.method_type}`)
  const config = q.method_config as Config
  return {
    id: q.id,
    title: q.title,
    method: known,
    options: q.options.map((o) => ({ id: o.id, label: o.label })),
    maxChoices: known === "multiple" ? config?.max_choices : undefined,
    scale: known === "rating" ? config?.scale_max : undefined,
  }
}

type Known = Pick<Schemas["ElectionSummary"], "id" | "title" | "status" | "secrecy" | "opens_at" | "closes_at"> & Partial<Schemas["Election"]>

/** Lists leave out most of an election; what is missing stays empty. */
function toElection(e: Known): Election {
  return {
    id: e.id,
    title: e.title,
    description: e.description ?? "",
    tenantId: e.owner_tenant_id ?? "",
    collection: "",
    status: e.status,
    opensAt: e.opens_at,
    closesAt: e.closes_at,
    secrecy: e.secrecy,
    resultsVisibility: e.results_visibility ?? "after_release",
    questions: (e.questions ?? []).map(toQuestion),
    groupIds: (e.eligible_groups ?? []).map((g) => g.group_id),
    eligibleCount: e.eligible_count ?? 0,
    votedCount: 0,
    quorumPercent: e.quorum?.kind === "percent" ? (e.quorum.value ?? 0) : 0,
    voterLimit: e.voter_limit ?? undefined,
  }
}

function methodConfig(q: Question): unknown {
  switch (q.method) {
    case "single":
      return {}
    case "multiple":
      return { min_choices: 1, max_choices: q.maxChoices ?? q.options.length }
    case "rating":
      return { scale_min: 1, scale_max: q.scale ?? 5 }
  }
}

/** What a new election and a changed draft have in common. */
function toBody(e: ElectionInput) {
  return {
    title: e.title,
    description: e.description,
    secrecy: e.secrecy,
    opens_at: e.opensAt,
    closes_at: e.closesAt,
    quorum: e.quorumPercent > 0 ? { kind: "percent" as const, value: e.quorumPercent } : { kind: "none" as const },
    results_visibility: e.resultsVisibility,
    eligible_groups: e.groupIds.map((id) => ({ group_id: id, include_subgroups: true })),
    questions: e.questions.map((q) => ({
      title: q.title,
      method_type: VOTING_METHOD[q.method],
      method_config: methodConfig(q),
      options: q.options.map((o) => ({ label: o.label })),
    })),
  }
}

const read = (id: string) => call(client.GET("/elections/v1/elections/{id}", { params: { path: { id } } }))

/** `POST /elections/{id}:<action>`. */
const act = (id: string, action: "schedule" | "unschedule" | "open" | "close" | "release") =>
  call(client.POST("/elections/v1/elections/{id}", { params: { path: { id: `${id}:${action}` } } }))

async function create(e: ElectionInput) {
  return toElection(await call(client.POST("/elections/v1/elections", { body: { ...toBody(e), owner_tenant_id: e.tenantId } })))
}

export const adminElections: Pick<AdminApi, "elections" | "election" | "saveElection" | "transition"> = {
  elections: async (orgId) => {
    const tree = subtree(orgId)
    const list = await pages((cursor) => client.GET("/elections/v1/elections", { params: { query: { limit: 100, cursor } } }))
    return Promise.all(
      list
        .filter((e) => tree.includes(e.owner_tenant_id))
        // The overview shows the quorum of open elections; at most a plan's worth of them.
        .map(async (e) => toElection(e.status === "open" ? await read(e.id) : e)),
    )
  },
  election: async (id) => {
    try {
      const e = toElection(await read(id))
      if (e.status !== "draft" && e.status !== "scheduled") return e
      const now = await call(client.GET("/elections/v1/elections/{id}/eligibility", { params: { path: { id } } }))
      return { ...e, eligibleCount: now.eligible_count }
    } catch (e) {
      if (e instanceof ApiError && e.status === 404) return null
      throw e
    }
  },
  saveElection: async (_userId, input, id) => {
    if (!id) return create(input)
    return toElection(await call(client.PATCH("/elections/v1/elections/{id}", { params: { path: { id } }, body: toBody(input) })))
  },
  transition: async (_userId, id, action) => {
    if (action === "duplicate") {
      const original = toElection(await read(id))
      return create({ ...original, title: `${original.title} (copy)` })
    }
    return toElection(await act(id, action))
  },
}

const listMine = () => pages((cursor) => client.GET("/elections/v1/me/elections", { params: { query: { limit: 100, cursor } } }))

/** The signed-in user's elections and what the voting panel shows for one. */
export const voterElections = {
  mine: async (userId: string): Promise<Election[]> =>
    isLive("elections") ? (await listMine()).map(toElection) : mockApi.myElections(userId),

  votingView: async (userId: string, id: string): Promise<VotingView> => {
    // The mocked elections keep their links while the Ballot Box is mocked.
    const mocked = await mockApi.votingView(userId, id)
    if (mocked.state !== "not_found" || !isLive("elections")) return mocked
    const found = (await listMine()).find((e) => e.id === id)
    if (!found) return { state: "not_found" }
    const election = toElection(found)
    return { state: election.status === "open" ? "not_built" : "closed", election }
  },
}
