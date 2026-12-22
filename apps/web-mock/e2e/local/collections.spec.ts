// Election collections and optional questions: an admin limits a manager to a collection,
// who runs an election in it, and a voter leaves a question out.

import { expect, test, type Page } from "@playwright/test"

const stamp = Date.now().toString(36)
const collection = `Societies ${stamp}`
const title = `Chess club ${stamp}`

async function signInAs(page: Page, name: string, path: string) {
  await page.goto(path)
  await page.getByRole("button", { name: new RegExp(name) }).click()
}

test("a manager runs the elections of one collection, and a voter skips a question", async ({ browser }) => {
  const admin = await (await browser.newContext()).newPage()
  await signInAs(admin, "Tara Allen", "/admin/collections")
  await expect(admin.getByText("Student council", { exact: true })).toBeVisible()
  await expect(admin.locator("main [data-mock]")).toHaveCount(0)
  await admin.getByRole("button", { name: "New collection" }).click()
  await admin.getByLabel("Name", { exact: true }).fill("Clubs")
  await admin.getByRole("button", { name: "Create", exact: true }).click()
  await admin.getByRole("button", { name: "Rename Clubs" }).click()
  await admin.getByLabel("Name", { exact: true }).fill(collection)
  await admin.getByRole("button", { name: "Rename", exact: true }).click()
  await admin.getByRole("button", { name: `Assign a manager to ${collection}` }).click()
  await admin.getByRole("combobox", { name: "User or group" }).click()
  await admin.getByRole("option", { name: "Vincent Garcia" }).click()
  await admin.getByRole("button", { name: "Assign", exact: true }).click()
  const remove = admin.getByRole("button", { name: `Remove Vincent Garcia from ${collection}` })
  await expect(remove).toBeVisible()

  const manager = await (await browser.newContext()).newPage()
  await signInAs(manager, "Vincent Garcia", "/admin/elections")
  // Vincent belongs to a unit; the collection is the organization's.
  await manager.getByRole("button", { name: "Faculty of Engineering" }).click()
  await manager.getByRole("menuitem", { name: "Northbridge University" }).click()
  await expect(manager.getByText("Activities in the collections assigned to you.")).toBeVisible()
  await expect(manager.getByText("Library opening hours")).toHaveCount(0)
  await manager.getByRole("link", { name: "New", exact: true }).first().click()
  await manager.getByLabel("Title").fill(title)
  await manager.getByRole("button", { name: "Save draft" }).click()
  await expect(manager.locator("p", { hasText: "Choose a collection" })).toBeVisible()
  await manager.getByRole("combobox", { name: "Collection" }).click()
  await expect(manager.getByRole("option")).toHaveText([collection])
  await manager.getByRole("option", { name: collection }).click()
  await manager.getByLabel("Question 1", { exact: true }).fill("Who should be captain?")
  await manager.getByPlaceholder("Option 1").fill("Ada")
  await manager.getByPlaceholder("Option 2").fill("Grace")
  await manager.getByText("Voters may skip this question").click()
  await manager.getByText("Students", { exact: true }).click()
  await manager.getByRole("button", { name: "Save draft" }).click()
  await expect(manager.getByRole("heading", { name: title, level: 1 })).toBeVisible()
  await expect(manager.getByText(collection).first()).toBeVisible()
  await manager.getByRole("button", { name: "Open voting" }).click()
  await manager.getByRole("alertdialog").getByRole("button", { name: "Open voting" }).click()
  await expect(manager.getByRole("button", { name: "Close voting" })).toBeVisible()
  const id = manager.url().split("/").pop()

  const voter = await (await browser.newContext()).newPage()
  await signInAs(voter, "Victor Patel", `/vote/${id}`)
  await voter.getByRole("button", { name: "Start voting" }).click()
  await expect(voter.getByText("Optional", { exact: true })).toBeVisible()
  await voter.getByRole("radio", { name: "Ada" }).click()
  await voter.getByRole("button", { name: "Clear answer" }).click()
  await voter.getByRole("button", { name: "Skip" }).click()
  await expect(voter.getByText("Not answered")).toBeVisible()
  await voter.getByRole("button", { name: "Submit ballot" }).click()
  await expect(voter.getByRole("heading", { name: "Thank you for voting" })).toBeVisible()

  // Without events about the collection, the manager's page asks for the figures.
  await expect(manager.getByText("33.3%", { exact: true })).toBeVisible({ timeout: 15_000 })
  await manager.getByRole("button", { name: "Close voting" }).click()
  await manager.getByRole("alertdialog").getByRole("button", { name: "Close voting" }).click()
  await expect(manager.getByText("1 ballot = 1 participation. Totals match.")).toBeVisible()

  await admin.reload()
  await expect(admin.getByRole("button", { name: `Delete ${collection}` })).toBeDisabled()
  await remove.click()
  await expect(remove).toHaveCount(0)
})
