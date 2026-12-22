// A production build has no demo data: what the platform cannot serve yet is left out.

import { expect, test } from "@playwright/test"

test("the demo elections of the mocks do not exist", async ({ page }) => {
  await page.goto("/vote/library-hours")
  await page.getByRole("button", { name: /Vera Chen/ }).click()
  await expect(page.getByRole("heading", { name: "Not found" })).toBeVisible()
})

test("a tenant admin sees no audit, and nothing is marked as sample data", async ({ page }) => {
  await page.goto("/admin/audit")
  await page.getByRole("button", { name: /Tara Allen/ }).click()
  await expect(page).toHaveURL(/\/admin$/)
  await expect(page.getByRole("heading", { name: "Overview", level: 1 })).toBeVisible()
  await expect(page.getByRole("link", { name: "Webhooks", exact: true })).toBeVisible()
  await expect(page.getByRole("link", { name: "Audit", exact: true })).toHaveCount(0)
  await expect(page.getByText("Recent activity")).toHaveCount(0)
  await expect(page.locator("[data-mock]")).toHaveCount(0)
})
