// `npm run dev:mock`: every screen works without a server, on demo data that says so.

import { expect, test } from "@playwright/test"

test("the voting panel shows every state of an election", async ({ page }) => {
  await page.goto("/vote/robotics-captain")
  await expect(page.getByRole("heading", { name: "This election is full" })).toBeVisible()
  await page.goto("/vote/library-hours")
  await expect(page.getByRole("heading", { name: "Library opening hours" })).toBeVisible()
  await page.goto("/vote/sustainability") // a survey
  await expect(page.getByRole("heading", { name: "You have already taken part" })).toBeVisible()
  await page.goto("/vote/staff-pension")
  await expect(page.getByRole("heading", { name: "You are not eligible to vote" })).toBeVisible()
})

test("a tenant admin sees sample audit records, marked as such", async ({ page }) => {
  await page.goto("/me")
  await page.evaluate(() => localStorage.setItem("votehub.mock.user", "u-tara"))
  await page.goto("/admin")
  await expect(page.getByRole("heading", { name: "Recent activity" })).toBeVisible()
  await page.getByRole("link", { name: "Audit", exact: true }).click()
  await expect(page.getByRole("heading", { name: "Audit", level: 1 })).toBeVisible()
  await expect(page.locator("main [data-mock]")).not.toHaveCount(0)
  await expect(page.getByText("Night shuttle routes").first()).toBeVisible()
})

test("a product administrator sees the demo accounts", async ({ page }) => {
  await page.goto("/me")
  await page.evaluate(() => localStorage.setItem("votehub.mock.user", "u-admin"))
  await page.goto("/product/tenants")
  await expect(page.getByText("Harbor Institute of Technology").first()).toBeVisible()
})
