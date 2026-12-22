// The election screens against the server of testing/e2e/web_server.py.

import { expect, test, type Page } from "@playwright/test"

import { runElection } from "../election-flow.js"

const title = `Nobody ${Date.now().toString(36)}`

async function signInAs(page: Page, name: string, path: string) {
  await page.goto(path)
  await page.getByRole("button", { name: new RegExp(name) }).click()
}

for (const secret of [false, true]) {
  test(`a voter votes in ${secret ? "a secret" : "an open"} election`, async ({ browser }) => {
    await runElection(browser, (page, who, path) => signInAs(page, who === "manager" ? "Marcus Okafor" : "Vera Chen", path), secret, 3)
  })
}

test("the server's refusal is shown", async ({ page }) => {
  await signInAs(page, "Tom Abbott", "/admin/elections/new")
  await page.getByLabel("Title").fill(title)
  await page.getByPlaceholder(/question/i).first().fill("Is anybody there?")
  await page.getByPlaceholder(/option/i).nth(0).fill("Yes")
  await page.getByPlaceholder(/option/i).nth(1).fill("No")
  await page.getByLabel("Voting closes").fill("2020-01-02T10:00")
  await page.getByLabel("Voting opens").fill("2020-01-01T10:00")
  await page.getByText("Members", { exact: true }).click()
  await page.getByRole("button", { name: /^Schedule|Save (&|and) schedule/ }).click()
  // The draft is kept and opened; only the scheduling was refused.
  await expect(page.locator("[data-sonner-toast][data-type=error]")).toBeVisible()
  await expect(page.getByRole("heading", { name: title, level: 1 })).toBeVisible()
  await expect(page.getByRole("link", { name: "Edit" })).toBeVisible()
})
