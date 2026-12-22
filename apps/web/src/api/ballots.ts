// Ballot Box in the shapes the voting screens use: the ballot form, casting and the
// voter's own participation.

import { ApiError } from "./errors"
import type { Answers, Election, ElectionResult, Participation, Question, VotingView } from "./types"

import { call, client, pages, type Schemas } from "./client"
import { toQuestion, voterElections } from "./elections"
import { mocked, mocks } from "./mock"
import { isLive } from "./mode"
import { resultOf } from "./results"

/** How many released results are shown. */
export const LATEST_RESULTS = 20

const isId = (text: string) => /^[0-9a-f-]{36}$/i.test(text)

/** The mocked elections have readable ids and stay reachable in mock mode: they show every state. */
export const isMocked = (electionId: string) => mocks !== undefined && (!isLive("ballot-box") || !isId(electionId))

function toChoice(q: Question, answer: Answers[string] | undefined): unknown {
  if (q.method === "rating") return { ratings: answer }
  const picked = Array.isArray(answer) ? answer : []
  return q.method === "single" ? { option_id: picked[0] } : { option_ids: picked }
}

/** Whether the voter chose anything; an optional question may stay without. */
export const isAnswered = (answer: Answers[string] | undefined): answer is Answers[string] =>
  answer !== undefined && (Array.isArray(answer) ? answer : Object.keys(answer)).length > 0

type ChoiceValue = { option_id?: string; option_ids?: string[]; ratings?: Record<string, number> }

function toAnswer(value: unknown): Answers[string] {
  const choice = value as ChoiceValue
  return choice.ratings ?? choice.option_ids ?? (choice.option_id ? [choice.option_id] : [])
}

function toParticipation(p: Schemas["Participation"], choices?: Schemas["Choice"][] | null): Participation {
  return {
    electionId: p.election_id,
    // Of a secret ballot only the day is known.
    votedAt: p.cast_at ?? p.cast_on,
    receipt: p.receipt,
    answers: choices ? Object.fromEntries(choices.map((c) => [c.question_id, toAnswer(c.value)])) : undefined,
  }
}

function toElection(form: Schemas["BallotForm"]): Election {
  return {
    id: form.election_id,
    title: form.title,
    description: form.description ?? "",
    tenantId: form.owner_tenant_id,
    collection: "",
    kind: form.kind,
    status: form.status,
    opensAt: form.opens_at,
    closesAt: form.closes_at,
    secrecy: form.secret ? "secret" : "open",
    resultsVisibility: form.results_visibility,
    questions: form.questions.map(toQuestion),
    groupIds: [],
    eligibleCount: 0,
    votedCount: 0,
    quorumPercent: 0,
  }
}

function toView(form: Schemas["BallotForm"]): VotingView {
  const election = toElection(form)
  const participation = form.participation ? toParticipation(form.participation, form.own_choices) : undefined
  const view = { election, participation }
  if (form.status === "released") return { state: "released", ...view }
  if (participation) return { state: "already_voted", ...view }
  if (form.status !== "open" || new Date(form.closes_at).getTime() <= Date.now()) return { state: "closed", ...view }
  return { state: form.voter_limit_reached ? "voter_limit" : "ready", ...view }
}

export const ballots = {
  view: async (userId: string, electionId: string): Promise<VotingView> => {
    if (isMocked(electionId)) return mocked().voterApi.votingView(userId, electionId)
    if (!isId(electionId)) return { state: "not_found" }
    try {
      const params = { path: { election_id: electionId } }
      const view = toView(await call(client.GET("/ballot-box/v1/elections/{election_id}/ballot-form", { params })))
      return view.state === "released" && isLive("results") ? { ...view, result: await resultOf(electionId) } : view
    } catch (e) {
      if (e instanceof ApiError && e.status === 404) return { state: "not_found" }
      if (e instanceof ApiError && e.status === 403) return { state: "not_eligible" }
      throw e
    }
  },

  cast: async (userId: string, election: Election, answers: Answers): Promise<Participation> => {
    if (isMocked(election.id)) return mocked().voterApi.cast(userId, election.id, answers)
    const answered = election.questions.filter((q) => isAnswered(answers[q.id]))
    const choices = answered.map((q) => ({ question_id: q.id, value: toChoice(q, answers[q.id]) }))
    const params = { path: { election_id: election.id } }
    const receipt = await call(client.POST("/ballot-box/v1/elections/{election_id}/ballots", { params, body: { choices } }))
    return { electionId: receipt.election_id, votedAt: receipt.cast_at, receipt: receipt.receipt }
  },

  /** Where the user voted, latest first. */
  mine: async (userId: string): Promise<Participation[]> => {
    if (mocks && !isLive("ballot-box")) return mocks.voterApi.myParticipations(userId)
    const list = await pages((cursor) => client.GET("/ballot-box/v1/me/participations", { params: { query: { limit: 100, cursor } } }))
    return list.map((p) => toParticipation(p)).sort((a, b) => b.votedAt.localeCompare(a.votedAt))
  },

  /** The user's open elections whose results are shown while voting runs. */
  followed: async (userId: string): Promise<Election[]> => {
    const open = (await voterElections.mine(userId)).filter((e) => e.status === "open")
    // The questions and the visibility are in the ballot form.
    const views = await Promise.all(open.map((e) => ballots.view(userId, e.id)))
    return views.flatMap(({ election }) => (election?.resultsVisibility === "live" ? [election] : []))
  },

  /** The latest released results of the user's elections. */
  results: async (userId: string): Promise<{ election: Election; result: ElectionResult }[]> => {
    if (mocks && !isLive("results")) return mocks.voterApi.myResults(userId)
    const released = (await voterElections.mine(userId)).filter((e) => e.status === "released")
    const latest = released.sort((a, b) => b.closesAt.localeCompare(a.closesAt)).slice(0, LATEST_RESULTS)
    // The questions are in the ballot form.
    const views = await Promise.all(latest.map((e) => ballots.view(userId, e.id)))
    return views.flatMap(({ election, result }) => (election && result ? [{ election, result }] : []))
  },
}
