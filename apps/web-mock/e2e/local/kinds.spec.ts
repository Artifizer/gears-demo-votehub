// Elections, polls and surveys: the type chooses words and suggests rules.

import { expect, test, type Page } from "@playwright/test"

async function signInAs(page: Page, name: string, path: string) {
  await page.goto(path)
  await page.getByRole("button", { name: new RegExp(name) }).click()
}

test("the type suggests rules and keeps what the manager has set", async ({ page }) => {
  await signInAs(page, "Marcus Okafor", "/admin/elections/new")
  await expect(page.getByText("Quorum: 25% turnout")).toBeVisible()
  const live = page.getByRole("radio", { name: /^Live/ })
  const released = page.getByRole("radio", { name: /^After release/ })
  await page.getByRole("radio", { name: /^Poll/ }).click()
  await expect(page.getByRole("heading", { name: "New poll" })).toBeVisible()
  await expect(live).toBeChecked()
  await expect(page.getByText("No quorum", { exact: true })).toBeVisible()
  // A secret ballot shows no live results, whatever the type suggests.
  await page.getByRole("radio", { name: /^Secret ballot/ }).click()
  await expect(released).toBeChecked()
  await page.getByRole("radio", { name: /^Survey/ }).click()
  await page.getByRole("radio", { name: /^Poll/ }).click()
  await expect(page.getByRole("radio", { name: /^Secret ballot/ })).toBeChecked()
  await expect(released).toBeChecked()
})

test("a survey is made, found by its type and answered", async ({ browser }) => {
  const title = `Canteen ${Date.now().toString(36)}`
  const manager = await (await browser.newContext()).newPage()
  await signInAs(manager, "Marcus Okafor", "/admin/elections/new")
  await manager.getByRole("radio", { name: /^Survey/ }).click()
  await manager.getByLabel("Title").fill(title)
  await manager.getByPlaceholder(/question/i).first().fill("How is the food?")
  await manager.getByPlaceholder(/option/i).nth(0).fill("Good")
  await manager.getByPlaceholder(/option/i).nth(1).fill("Bad")
  await expect(manager.getByRole("checkbox", { name: "Voters may skip this question" })).toBeChecked()
  await manager.getByText("Students", { exact: true }).click()
  await manager.getByRole("button", { name: "Save draft" }).click()
  await expect(manager.getByRole("heading", { name: title, level: 1 })).toBeVisible()
  await manager.getByRole("button", { name: "Open voting" }).click()
  await manager.getByRole("alertdialog").getByRole("button", { name: "Open voting" }).click()
  await expect(manager.getByText("Opened: ")).toBeVisible()

  await manager.goto("/admin/elections")
  const row = manager.getByRole("row").filter({ hasText: title })
  const menu = manager.locator("[data-slot=sidebar-menu-sub]")
  await menu.getByRole("link", { name: "Polls" }).click()
  await expect(manager.getByRole("heading", { name: "Polls", level: 1 })).toBeVisible()
  await expect(manager.getByRole("columnheader", { name: "Results" })).toBeVisible()
  await expect(row).toHaveCount(0)
  await manager.getByRole("combobox", { name: "Type" }).click()
  await manager.getByRole("option", { name: "Survey" }).click()
  await expect(menu.getByRole("link", { name: "Surveys" })).toHaveAttribute("aria-current", "page")
  await expect(manager.getByRole("columnheader", { name: "Response rate" })).toBeVisible()
  await expect(row).toBeVisible()

  const voter = await (await browser.newContext()).newPage()
  await signInAs(voter, "Vera Chen", "/me")
  const card = voter.getByRole("article").or(voter.locator("[data-slot=card]")).filter({ hasText: title })
  await card.getByRole("link", { name: /Take part/ }).click()
  await voter.getByRole("button", { name: "Start survey" }).click()
  await voter.getByRole("radio", { name: "Good" }).click()
  await voter.getByRole("button", { name: "Next" }).click()
  await expect(voter.getByRole("heading", { name: "Review your answers" })).toBeVisible()
  await voter.getByRole("button", { name: "Submit answers" }).click()
  await expect(voter.getByRole("heading", { name: "Thank you for taking part" })).toBeVisible()
})
