// Live updates over the Event Broker stream: the screens change while nobody reloads them
// and nothing is asked for again and again (ADR-0016 "Confirmation").

import { expect, test, type APIRequestContext, type Page } from "@playwright/test"

const SERVER = "http://127.0.0.1:8188/cf"
const NORTH = "6e6f7274-6862-4000-8000-000000000001"
const STUDENTS = "67726f75-7000-4000-8000-000000000001"
const SINGLE = "gts.cf.toolkit.plugins.plugin.v1~vh.votehub.methods.voting_method.v1~vh.votehub.methods.single_choice.v1"

/** Calls the server as a demo user. */
function as(request: APIRequestContext, user: string) {
  return async (method: "GET" | "POST", path: string, data?: unknown) => {
    const response = await request.fetch(SERVER + path, { method, data, headers: { authorization: `Bearer dev-${user}` } })
    expect(response.ok(), `${method} ${path}: ${await response.text()}`).toBe(true)
    return (await response.json()) as Record<string, any> // oxlint-disable-line no-explicit-any
  }
}

async function open(request: APIRequestContext, title: string, visibility: string): Promise<string> {
  const manager = as(request, "nb.manager")
  const { id } = await manager("POST", "/elections/v1/elections", {
    title,
    owner_tenant_id: NORTH,
    secrecy: "open",
    quorum: { kind: "none" },
    results_visibility: visibility,
    opens_at: new Date(Date.now() + 3_600_000).toISOString(),
    closes_at: new Date(Date.now() + 7_200_000).toISOString(),
    eligible_groups: [{ group_id: STUDENTS, include_subgroups: true }],
    questions: [{ title: "Who?", method_type: SINGLE, method_config: {}, options: [{ label: "Ada" }, { label: "Grace" }] }],
  })
  await manager("POST", `/elections/v1/elections/${id}:open`)
  return id as string
}

async function vote(request: APIRequestContext, user: string, id: string) {
  const voter = as(request, user)
  const form = await voter("GET", `/ballot-box/v1/elections/${id}/ballot-form`)
  const [question] = form.questions
  await voter("POST", `/ballot-box/v1/elections/${id}/ballots`, {
    choices: [{ question_id: question.id, value: { option_id: question.options[0].id } }],
  })
}

/** Opens a page and waits until its event stream delivers. */
async function signInLive(page: Page, name: string, path: string) {
  await page.goto(path)
  const stream = page.waitForResponse((r) => r.url().includes("events:sse") && r.ok())
  await page.getByRole("button", { name: new RegExp(name) }).click()
  await stream
}

test("a manager watches the ballots arrive without polling", async ({ page, request }) => {
  const id = await open(request, `Live ${Date.now().toString(36)}`, "after_release")
  // Until the Results Engine has heard of the opening, the page asks again.
  await expect(async () => void (await as(request, "nb.manager")("GET", `/results/v1/elections/${id}/live-state`))).toPass()
  await signInLive(page, "Marcus Okafor", `/admin/elections/${id}`)
  await expect(page.getByText("0.0%", { exact: true })).toBeVisible()
  await page.waitForLoadState("load")
  await page.waitForTimeout(1_500)
  const asked: string[] = []
  page.on("request", (r) => asked.push(new URL(r.url()).pathname))
  await vote(request, "nb.voter1", id)
  // Within two seconds of the accepted ballot (VH-LIVE-001).
  await expect(page.getByText("33.3%", { exact: true })).toBeVisible({ timeout: 2_000 })
  await vote(request, "nb.voter2", id)
  await expect(page.getByText("66.7%", { exact: true })).toBeVisible({ timeout: 2_000 })
  await expect(page.getByText(/^2 · /)).toBeVisible()
  expect(asked).toEqual([])
})

test("a voter sees new elections, running results and releases as they happen", async ({ page, request }) => {
  const now = Date.now().toString(36)
  await signInLive(page, "Vera Chen", "/me")
  const followed = await open(request, `Running ${now}`, "live")
  const later = await open(request, `Later ${now}`, "after_release")
  await expect(page.getByText(`Running ${now}`)).toBeVisible()
  await expect(page.getByText(`Later ${now}`)).toBeVisible()

  await page.getByRole("link", { name: "Results", exact: true }).first().click()
  const card = page.locator("[data-slot=card]").filter({ hasText: `Running ${now}` })
  await vote(request, "nb.voter2", followed)
  await expect(card.locator("[data-slot=tally-row]").filter({ hasText: /Ada.*1 · 100/ })).toBeVisible()
  await expect(card.getByText("Live", { exact: true })).toBeVisible()
  await expect(page.getByText(`Later ${now}`)).toHaveCount(0)

  const manager = as(request, "nb.manager")
  await manager("POST", `/elections/v1/elections/${later}:close`)
  // The answer is 404 until the Results Engine has heard of the election.
  await expect(async () => {
    expect((await manager("GET", `/results/v1/elections/${later}/results`)).stage).toBe("reconciled")
  }).toPass()
  await manager("POST", `/elections/v1/elections/${later}:release`)
  await expect(page.getByText(`Later ${now}`)).toBeVisible()
})
