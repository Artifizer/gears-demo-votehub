// Election Manager in the shapes the screens use: definitions, lifecycle, eligibility.
// Ballots are in ./ballots, turnout and results in ./results.

import { subtree } from "./directory"
import { ApiError } from "./errors"
import type { AdminApi, Election, ElectionInput, Question, VotingMethod } from "./types"

import { call, client, pages, type Schemas } from "./client"
import { VOTING_METHOD } from "./gts"
import { mocks } from "./mock"
import { isLive } from "./mode"
import { electionCollections } from "./platform"
import { turnoutOf, turnouts } from "./results"

type Config = { min_choices?: number; max_choices?: number; scale_max?: number } | null

type AnyQuestion = Pick<Schemas["Question"], "id" | "title" | "description" | "method_type" | "method_config" | "required"> & {
  options: { id: string; label: string }[]
}

export function toQuestion(q: AnyQuestion): Question {
  const known = (Object.keys(VOTING_METHOD) as VotingMethod[]).find((m) => VOTING_METHOD[m] === q.method_type)
  if (!known) throw new Error(`Unknown voting method ${q.method_type}`)
  const config = q.method_config as Config
  return {
    id: q.id,
    title: q.title,
    description: q.description || undefined,
    method: known,
    optional: !q.required,
    options: q.options.map((o) => ({ id: o.id, label: o.label })),
    minChoices: known === "multiple" ? config?.min_choices : undefined,
    maxChoices: known === "multiple" ? config?.max_choices : undefined,
    scale: known === "rating" ? config?.scale_max : undefined,
  }
}

type Known = Pick<Schemas["ElectionSummary"], "id" | "title" | "kind" | "status" | "secrecy" | "opens_at" | "closes_at"> & Partial<Schemas["Election"]>

type Collections = Awaited<ReturnType<typeof electionCollections>>

/** Lists leave out most of an election; what is missing stays empty. */
function toElection(e: Known, collections: Collections = []): Election {
  return {
    id: e.id,
    title: e.title,
    description: e.description ?? "",
    tenantId: e.owner_tenant_id ?? "",
    collection: collections.find((c) => c.id === e.collection_group_id)?.name ?? "",
    collectionId: e.collection_group_id ?? undefined,
    kind: e.kind,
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
      return { min_choices: q.minChoices ?? 1, max_choices: q.maxChoices ?? q.options.length }
    case "rating":
      return { scale_min: 1, scale_max: q.scale ?? 5 }
  }
}

/** What a new election and a changed draft have in common. */
function toBody(e: ElectionInput) {
  return {
    title: e.title,
    kind: e.kind,
    description: e.description,
    secrecy: e.secrecy,
    opens_at: e.opensAt,
    closes_at: e.closesAt,
    quorum: e.quorumPercent > 0 ? { kind: "percent" as const, value: e.quorumPercent } : { kind: "none" as const },
    results_visibility: e.resultsVisibility,
    eligible_groups: e.groupIds.map((id) => ({ group_id: id, include_subgroups: true })),
    questions: e.questions.map((q) => ({
      title: q.title,
      description: q.description ?? "",
      method_type: VOTING_METHOD[q.method],
      method_config: methodConfig(q),
      required: !q.optional,
      options: q.options.map((o) => ({ label: o.label })),
    })),
  }
}

/** The election with its turnout as Results Engine counts it. */
function counted(e: Election, turnout: Schemas["Turnout"] | undefined): Election {
  return turnout ? { ...e, votedCount: turnout.participated, eligibleCount: turnout.eligible } : e
}

const read = (id: string) => call(client.GET("/elections/v1/elections/{id}", { params: { path: { id } } }))

/** `POST /elections/{id}:<action>`. */
const act = (id: string, action: "schedule" | "unschedule" | "open" | "close" | "release") =>
  call(client.POST("/elections/v1/elections/{id}", { params: { path: { id: `${id}:${action}` } } }))

async function create(e: ElectionInput) {
  return toElection(await call(client.POST("/elections/v1/elections", { body: { ...toBody(e), owner_tenant_id: e.tenantId, collection_group_id: e.collectionId } })))
}

export const adminElections: Pick<AdminApi, "elections" | "election" | "saveElection" | "transition"> = {
  elections: async (orgId) => {
    const tree = subtree(orgId)
    const [list, voted, collections] = await Promise.all([
      pages((cursor) => client.GET("/elections/v1/elections", { params: { query: { limit: 100, cursor } } })),
      isLive("results") ? turnouts() : undefined,
      electionCollections(),
    ])
    return Promise.all(
      list
        .filter((e) => tree.includes(e.owner_tenant_id))
        // The overview shows the quorum of open elections; at most a plan's worth of them.
        .map(async (e) => counted(toElection(e.status === "open" ? await read(e.id) : e, collections), voted?.get(e.id))),
    )
  },
  election: async (id) => {
    try {
      const [found, collections] = await Promise.all([read(id), electionCollections()])
      const e = toElection(found, collections)
      if (e.status !== "draft" && e.status !== "scheduled") return counted(e, isLive("results") ? await turnoutOf(id) : undefined)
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

/** The signed-in user's elections, from their opening on. */
export const voterElections = {
  mine: async (userId: string): Promise<Election[]> =>
    mocks && !isLive("elections") ? mocks.voterApi.myElections(userId) : (await listMine()).map((e) => toElection(e)),
}
