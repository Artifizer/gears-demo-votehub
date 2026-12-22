// Results Engine in the shapes the screens use: turnout, live figures and results.

import { ApiError } from "@/mocks/api"
import type { LiveState } from "@/mocks/live"
import type { ElectionResult, QuestionResult } from "@/mocks/types"

import { call, client, pages, type Schemas } from "./client"

export interface StaffResults {
  /** How final the counting is. */
  stage: Schemas["ResultsStage"]
  /** The compared totals, once voting has ended. */
  reconciliation?: Schemas["Reconciliation"]
  result: ElectionResult
}

type Outcome = { counts: Record<string, number>; averages?: Record<string, number> }

function toQuestionResult(q: Schemas["QuestionTally"]): QuestionResult {
  const { counts, averages } = q.outcome as Outcome
  return {
    questionId: q.question_id,
    tallies: Object.entries(counts).map(([optionId, count]) => ({ optionId, count })),
    averages: averages && Object.entries(averages).map(([optionId, average]) => ({ optionId, average })),
  }
}

function toResult(r: Schemas["ElectionResults"]): ElectionResult {
  return {
    electionId: r.election_id,
    releasedAt: r.released_at ?? undefined,
    turnout: r.turnout.participated,
    eligible: r.turnout.eligible,
    quorumReached: r.quorum_met,
    suppressed: r.suppressed,
    questions: (r.questions ?? []).map(toQuestionResult),
  }
}

/** Undefined instead of a "not found": the engine hears of an opening a moment later. */
async function found<T>(request: Promise<T>): Promise<T | undefined> {
  try {
    return await request
  } catch (e) {
    if (e instanceof ApiError && e.status === 404) return undefined
    throw e
  }
}

const at = (id: string) => ({ params: { path: { election_id: id } } })

const read = (id: string) => found(call(client.GET("/results/v1/elections/{election_id}/results", at(id))))

/** What the caller may see of an election's results. */
export async function resultOf(id: string): Promise<ElectionResult | undefined> {
  const results = await read(id)
  return results && toResult(results)
}

/** The results with their totals, for those who run the election. */
export async function staffResults(id: string): Promise<StaffResults | null> {
  const results = await read(id)
  if (!results) return null
  return { stage: results.stage, reconciliation: results.reconciliation ?? undefined, result: toResult(results) }
}

/** Downloads the released results as a CSV file. */
export async function downloadResults(id: string): Promise<void> {
  const file = await call(client.POST("/results/v1/elections/{election_id}/exports", { ...at(id), body: { format: "csv" } }))
  // Excel reads UTF-8 only with a byte order mark.
  const url = URL.createObjectURL(new Blob(["\uFEFF", file.content], { type: "text/csv;charset=utf-8" }))
  const link = document.createElement("a")
  link.href = url
  link.download = file.file_name
  link.click()
  // Some browsers start the download after the click has returned.
  setTimeout(() => URL.revokeObjectURL(url), 10_000)
}

export const turnoutOf = (id: string) => found(call(client.GET("/results/v1/elections/{election_id}/turnout", at(id))))

/** Turnout of every election the caller may follow, by election. */
export async function turnouts(): Promise<Map<string, Schemas["Turnout"]>> {
  const list = await pages((cursor) => client.GET("/results/v1/turnout", { params: { query: { limit: 1000, cursor } } }))
  return new Map(list.map((t) => [t.election_id, t]))
}

/** Ballots of the last 30 days in the elections the caller may follow. */
export async function ballotsPerDay(): Promise<{ day: string; ballots: number }[]> {
  return (await call(client.GET("/results/v1/overview"))).ballots_per_day
}

const HOUR = 3_600_000

/** The ballots per hour as a growing total, up to `end`. */
function toSeries(history: Schemas["TurnoutHour"][], end: number): LiveState["series"] {
  if (history.length === 0) return []
  const series = [{ t: new Date(history[0].hour).getTime(), voted: 0 }]
  let voted = 0
  for (const { hour, accepted } of history) {
    const start = new Date(hour).getTime()
    // Nobody voted in the hours that are left out.
    if (start > series[series.length - 1].t) series.push({ t: start, voted })
    voted += accepted
    series.push({ t: Math.max(start, Math.min(start + HOUR, end)), voted })
  }
  if (end > series[series.length - 1].t) series.push({ t: end, voted })
  return series
}

/** The figures of an election now. */
export async function liveState(id: string, isOpen: boolean): Promise<LiveState | null> {
  const state = await found(call(client.GET("/results/v1/elections/{election_id}/live-state", at(id))))
  if (!state) return null
  const tallies = state.tallies ?? []
  return {
    seq: state.seq,
    votedCount: state.turnout.participated,
    eligibleCount: state.turnout.eligible,
    series: toSeries(state.history, isOpen ? Date.now() : new Date(state.turnout.updated_at).getTime()),
    tallies: tallies.length ? Object.fromEntries(tallies.map((t) => [t.question_id, (t.outcome as Outcome).counts])) : undefined,
  }
}
