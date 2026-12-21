// The mocked elections work for real users: the voter flow and the manager's view.

import { expect, test } from "@playwright/test"

test("a voter casts a ballot once", async ({ page }) => {
  await page.goto("/vote/robotics-captain")
  await page.getByRole("button", { name: /Maya Chen/ }).click()
  await expect(page.getByRole("heading", { name: "This election is full" })).toBeVisible()
  await page.goto("/vote/library-hours")
  await expect(page.getByRole("heading", { name: "Library opening hours" })).toBeVisible()
  await page.goto("/vote/sustainability")
  await expect(page.getByRole("heading", { name: "You have already voted" })).toBeVisible()
  await page.goto("/vote/staff-pension")
  await expect(page.getByRole("heading", { name: "You are not eligible to vote" })).toBeVisible()
})

test("an election manager sees the elections of the university", async ({ page }) => {
  await page.goto("/admin/elections")
  await page.getByRole("button", { name: /Daniel Okafor/ }).click()
  await expect(page.getByText("Library opening hours")).toBeVisible()
  await expect(page.getByText("Engineering Faculty Council 2027")).toBeVisible()
  await expect(page.getByText("Mock", { exact: true }).first()).toBeVisible()
})
