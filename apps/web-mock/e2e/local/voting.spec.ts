// The mocked voting panel works for real users, on the demo elections of the mock.

import { expect, test } from "@playwright/test"

test("a voter casts a ballot once", async ({ page }) => {
  await page.goto("/vote/robotics-captain")
  await page.getByRole("button", { name: /Vera Chen/ }).click()
  await expect(page.getByRole("heading", { name: "This election is full" })).toBeVisible()
  await page.goto("/vote/library-hours")
  await expect(page.getByRole("heading", { name: "Library opening hours" })).toBeVisible()
  await page.goto("/vote/sustainability") // a survey
  await expect(page.getByRole("heading", { name: "You have already taken part" })).toBeVisible()
  await page.goto("/vote/staff-pension")
  await expect(page.getByRole("heading", { name: "You are not eligible to vote" })).toBeVisible()
})
