// The guides of Vote Admin and Product Admin: found from the overview, limited to what the
// user's roles allow, and every link of them opens a page of the panel.

import { expect, test, type Page } from "@playwright/test"

async function openGuide(page: Page, name: string, panel: "/admin" | "/product") {
  await page.goto(panel)
  await page.getByRole("button", { name: new RegExp(name) }).click()
  await page.getByRole("link", { name: "Read the guide" }).click()
  await expect(page).toHaveURL(new RegExp(`${panel}/guide$`))
  await expect(page.getByRole("heading", { name: "Guide", level: 1 })).toBeVisible()
}

/** A page that the user's roles do not open sends them elsewhere. */
async function everyLinkOpens(page: Page) {
  const links = page.getByRole("main").getByRole("link", { name: /^Open page/ })
  const paths = new Set(await links.evaluateAll((all) => all.map((a) => a.getAttribute("href") ?? "")))
  expect(paths.size).toBeGreaterThan(0)
  for (const path of paths) {
    await page.goto(path)
    await expect(page.getByRole("heading", { level: 1 })).toBeVisible()
    expect(new URL(page.url()).pathname).toBe(path)
  }
}

test("a tenant admin reads the guide of Vote Admin", async ({ page }) => {
  await openGuide(page, "Tara Allen", "/admin")
  for (const category of ["Getting started", "Voting", "People and access", "Settings and history"])
    await expect(page.getByRole("heading", { name: category, level: 2 })).toBeVisible()
  await everyLinkOpens(page)
})

test("an election manager reads only about voting", async ({ page }) => {
  await openGuide(page, "Marcus Okafor", "/admin")
  await expect(page.getByRole("heading", { name: "Create an election, poll or survey" })).toBeVisible()
  await expect(page.getByRole("heading", { name: "People and access" })).toHaveCount(0)
  await everyLinkOpens(page)
})

test("a product administrator reads the guide of Product Admin", async ({ page }) => {
  await openGuide(page, "Paul Adams", "/product")
  await expect(page.getByRole("heading", { name: "Change a plan or a limit" })).toBeVisible()
  await everyLinkOpens(page)
})
