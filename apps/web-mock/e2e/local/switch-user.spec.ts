// The demo flavour (`make demo-switch`): one UI that switches between the demo users.

import { expect, test } from "@playwright/test"

test("switching the user changes the identity, the panels and the data", async ({ page }) => {
  await page.goto("/admin/users")
  await page.getByRole("button", { name: /Tara Allen/ }).click()
  await expect(page.getByRole("row").filter({ hasText: "vera.chen@" })).toBeVisible()

  await page.getByRole("button", { name: /Tara Allen tara/ }).click()
  await page.getByRole("menuitem", { name: "Switch user" }).click()
  await page.getByRole("menuitemradio", { name: /Vera Chen/ }).click()
  await expect(page).toHaveURL(/\/me$/)
  await expect(page.getByRole("button", { name: /Vera Chen/ })).toBeVisible()
  const me = await page.evaluate(async () => (await fetch("/cf/access/v1/me", { headers: { authorization: `Bearer dev-${sessionStorage.getItem("votehub.demo.user")}` } })).json() as Promise<{ tenants: { roles: string[] }[] }>)
  expect(me.tenants.flatMap((t) => t.roles)).not.toContain("tenant_admin")

  // Another tenant: nothing of the first one is left.
  await page.getByRole("button", { name: /Vera Chen/ }).click()
  await page.getByRole("menuitem", { name: "Switch user" }).click()
  await page.getByRole("menuitemradio", { name: /Tom Abbott/ }).click()
  await expect(page.getByRole("button", { name: /Tom Abbott/ })).toBeVisible()
  await page.goto("/admin/users")
  await expect(page.getByRole("row").filter({ hasText: "tom.abbott@" })).toBeVisible()
  await expect(page.getByRole("row").filter({ hasText: "northbridge" })).toHaveCount(0)
})
