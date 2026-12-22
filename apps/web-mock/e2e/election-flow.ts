// One election through the screens of the real Election Manager and Ballot Box, on any server.

import { readFile } from "node:fs/promises"

import { expect, type Browser, type Page } from "@playwright/test"

/** Signs a demo user of Northbridge in and opens the page. */
type SignIn = (page: Page, who: "manager" | "voter", path: string) => Promise<void>

const notMocked = (page: Page) => expect(page.locator("main [data-mock]")).toHaveCount(0)

/** Fills in the ballot that is on the screen and sends it. */
async function vote(voter: Page, title: string) {
  await expect(voter.getByRole("heading", { name: title })).toBeVisible()
  await expect(voter.locator("[data-mock]")).toHaveCount(0)
  await voter.getByRole("button", { name: "Start voting" }).click()
  await voter.getByRole("button", { name: "Next" }).click()
  await expect(voter.getByText("Choose one option")).toBeVisible()
  await voter.getByRole("radio", { name: "Ada" }).click()
  await voter.getByRole("button", { name: "Next" }).click()
  await expect(voter.getByRole("heading", { name: "Review your ballot" })).toBeVisible()
  // The ballot is sent ten times at once: the server takes one.
  const statuses: number[] = []
  await voter.route("**/ballots", async (route) => {
    const answers = await Promise.all(Array.from({ length: 10 }, () => route.fetch()))
    statuses.push(...answers.map((a) => a.status()).sort())
    await route.fulfill({ response: answers.find((a) => a.ok()) })
  })
  await voter.getByRole("button", { name: "Submit ballot" }).click()
  await expect(voter.getByRole("heading", { name: "Thank you for voting" })).toBeVisible()
  expect(statuses).toEqual([200, ...Array<number>(9).fill(409)])
}

/**
 * Draft, schedule, open, one vote, close, count, release. `members` is the size of the
 * Students group where the test knows it; otherwise the page tells.
 */
export async function runElection(browser: Browser, signIn: SignIn, secret = false, members?: number) {
  const title = `Library board ${Date.now().toString(36)}`
  const manager = await (await browser.newContext()).newPage()
  await signIn(manager, "manager", "/admin/elections/new")
  await manager.getByLabel("Title").fill(title)
  await manager.getByPlaceholder(/question/i).first().fill("Who should chair the board?")
  const options = manager.getByPlaceholder(/option/i)
  await options.nth(0).fill("Ada")
  await options.nth(1).fill("Grace")
  await manager.getByText("Students", { exact: true }).click()
  if (secret) await manager.getByText("Secret ballot", { exact: true }).click()
  await notMocked(manager)
  await manager.getByRole("button", { name: "Save draft" }).click()

  await expect(manager.getByRole("heading", { name: title, level: 1 })).toBeVisible()
  await notMocked(manager)
  await manager.getByRole("tab", { name: "Settings" }).click()
  const audience = manager.getByText(/^[\d,]+ members now/)
  await expect(audience).toBeVisible()
  const eligible = /^[\d,]+/.exec(await audience.innerText())?.[0] ?? ""
  const count = Number(eligible.replaceAll(",", ""))
  if (members === undefined) expect(count).toBeGreaterThan(1)
  else expect(count).toBe(members)
  await expect(manager.getByText("Students", { exact: true })).toBeVisible()
  const address = manager.url()

  const voter = await (await browser.newContext()).newPage()
  await signIn(voter, "voter", "/me")
  await expect(voter.getByRole("heading", { name: "Open for you" })).toBeVisible()
  await expect(voter.getByText(title)).toHaveCount(0)

  await manager.goto("/admin/elections")
  await manager.getByRole("button", { name: `Actions for ${title}` }).click()
  await manager.getByRole("menuitem", { name: "Schedule" }).click()
  const row = manager.getByRole("row").filter({ hasText: title })
  await expect(row.getByText("Scheduled")).toBeVisible()
  await manager.getByRole("button", { name: `Actions for ${title}` }).click()
  await manager.getByRole("menuitem", { name: "Open now" }).click()
  await manager.getByRole("button", { name: "Open voting" }).click()
  await expect(row.getByText(`0 / ${eligible}`, { exact: true })).toBeVisible()

  await voter.reload()
  await expect(voter.getByText(title)).toBeVisible()
  await voter.getByRole("article").or(voter.locator("[data-slot=card]")).filter({ hasText: title }).getByRole("link", { name: /Vote now/ }).click()
  await vote(voter, title)
  const ballot = voter.url()
  await voter.goto("/me/votes")
  await notMocked(voter)
  await voter.getByRole("row").filter({ hasText: title }).getByRole("button", { name: secret ? "Receipt" : "My answers" }).click()
  const answers = voter.getByRole("dialog")
  await expect(answers.getByText(/VH-\w{4}-\w{4}-\w{4}/)).toBeVisible()
  await expect(answers.getByText("Ada")).toHaveCount(secret ? 0 : 1)
  if (secret) await expect(answers.getByText("This was a secret ballot.")).toBeVisible()
  await voter.goto(ballot)
  await expect(voter.getByRole("heading", { name: "You have already voted" })).toBeVisible()
  await voter.goto("/me")
  await expect(voter.getByRole("heading", { name: "Open for you" })).toBeVisible()
  await expect(voter.getByText(title)).toHaveCount(0)

  await manager.goto(address)
  await expect(manager.getByText(`of ${eligible} in the snapshot`, { exact: true })).toBeVisible()
  await expect(manager.getByText(`${(100 / count).toFixed(1)}%`, { exact: true })).toBeVisible()
  await expect(manager.getByText("Secret ballot: only turnout is shown")).toHaveCount(secret ? 1 : 0)
  await notMocked(manager)
  await manager.getByRole("button", { name: "Close voting" }).click()
  await manager.getByRole("alertdialog").getByRole("button", { name: "Close voting" }).click()
  await expect(manager.getByText("Closed: ")).toBeVisible()

  // The ballots are counted and compared, then the manager releases the results.
  await expect(manager.getByText("1 ballot = 1 participation. Totals match.")).toBeVisible()
  await notMocked(manager)
  await voter.goto("/me/results")
  await expect(voter.getByRole("heading", { name: "Results" })).toBeVisible()
  await expect(voter.getByText(title)).toHaveCount(0)
  await manager.getByRole("button", { name: "Release results" }).first().click()
  await manager.getByRole("alertdialog").getByRole("button", { name: "Release results" }).click()
  await expect(manager.getByText("Results released: ")).toBeVisible()
  const exported = manager.waitForEvent("download")
  await manager.getByRole("button", { name: "Download CSV" }).click()
  const file = await readFile(await (await exported).path(), "utf8")
  expect(file).toContain(title)
  // The figures of one secret ballot are held back.
  expect(file).toMatch(secret ? /,Ada,,,,\r\n/ : /,Ada,1,1,100\.00,\r\n/)

  await voter.reload()
  await notMocked(voter)
  const turnout = new Intl.NumberFormat("en-US", { style: "percent", maximumFractionDigits: 1 }).format(1 / count)
  const card = voter.locator("[data-slot=card]").filter({ hasText: title })
  await expect(card.getByText(turnout, { exact: true })).toBeVisible()
  // One secret ballot would show who chose what.
  await expect(card.getByText(/^Too few secret ballots/)).toHaveCount(secret ? 1 : 0)
  const winner = card.locator("[data-slot=tally-row]").filter({ hasText: /Ada.*1 · 100/ })
  await expect(winner).toHaveCount(secret ? 0 : 1)
  await voter.goto(ballot)
  await expect(voter.getByText("You voted in this election.")).toBeVisible()
}
