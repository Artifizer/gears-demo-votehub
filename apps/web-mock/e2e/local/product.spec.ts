// Product Admin against the real gears: search across tenants, a change with its reason,
// and the audit.

import { expect, test, type Page } from "@playwright/test"

const stamp = Date.now().toString(36)

async function signInAs(page: Page, name: string, path: string) {
  await page.goto(path)
  await page.getByRole("button", { name: new RegExp(name) }).click()
}

const notMocked = (page: Page) => expect(page.locator("main [data-mock]")).toHaveCount(0)

test("a product administrator edits an election and a licence, and both are audited", async ({ page }) => {
  await signInAs(page, "Platform Administrator", "/product/elections")
  await page.getByLabel("Search elections").fill("engineering lab")
  await notMocked(page)
  await page.getByRole("link", { name: /Engineering lab/ }).click()
  await expect(page.getByText("Student council", { exact: true })).toBeVisible()
  await page.getByRole("button", { name: "Edit metadata" }).click()
  const title = `Engineering lab ${stamp}`
  await page.getByRole("dialog").getByLabel("Title").fill(title)
  const save = page.getByRole("button", { name: "Save and audit" })
  await page.getByLabel("Reason").fill("Ticket")
  await expect(save).toBeDisabled()
  const reason = `Ticket ${stamp}: a typo in the title`
  await page.getByLabel("Reason").fill(reason)
  await save.click()
  await expect(page.getByRole("heading", { name: title, level: 1 })).toBeVisible()
  await expect(page.getByText(`“${reason}”`)).toBeVisible()
  await notMocked(page)

  await page.goto("/product/licenses")
  await page.getByRole("link", { name: /Southgate University/ }).click()
  await page.getByRole("button", { name: "Change plan" }).click()
  const voters = page.getByLabel("Voters per election")
  const wanted = (await voters.inputValue()) === "40" ? "41" : "40"
  await voters.fill(wanted)
  await page.getByLabel("Reason").fill(`Ticket ${stamp}: more voters agreed`)
  await save.click()
  await expect(page.getByRole("main").getByText(wanted, { exact: true })).toBeVisible()
  await expect(page.getByRole("main").getByText("Voters per election").last()).toBeVisible()

  await page.goto("/product/audit")
  await page.getByLabel("Search audit").fill(stamp)
  await expect(page.getByText("2 records")).toBeVisible()
  await notMocked(page)

  for (const [path, heading] of [
    ["", "Overview"],
    ["/tenants", "Tenants"],
    ["/users", "Users"],
    ["/collections", "Collections"],
    ["/webhooks", "Webhooks"],
  ]) {
    await page.goto(`/product${path}`)
    await expect(page.getByRole("heading", { name: heading, level: 1 })).toBeVisible()
    await expect(page.locator("main [data-slot=skeleton]")).toHaveCount(0)
    await notMocked(page)
  }
})
