// The live screens of Vote Admin and Product Admin against a real server. Every run adds
// its own records, so the tests also pass on a server that already has some.

import { expect, test, type Page } from "@playwright/test"

const stamp = `${Date.now().toString(36)}${process.pid.toString(36)}`

async function signInAs(page: Page, name: string, path = "/") {
  await page.goto(path)
  await page.getByRole("button", { name: new RegExp(name) }).click()
}

test("a page asks to sign in first and is opened afterwards", async ({ page }) => {
  await signInAs(page, "Priya Raman", "/admin/users")
  await expect(page).toHaveURL(/\/admin\/users$/)
  await expect(page.getByRole("heading", { name: "Users", level: 1 })).toBeVisible()
  await expect(page.getByText("maya.chen@northbridge.example")).toBeVisible()
  await expect(page.getByRole("main").getByText("Mock", { exact: true })).toHaveCount(0)
})

test("signing out ends the session", async ({ page }) => {
  await signInAs(page, "Maya Chen", "/me/profile")
  await page.getByRole("button", { name: /Maya Chen/ }).click()
  await page.getByRole("menuitem", { name: "Sign out" }).click()
  await expect(page).toHaveURL(/\/sign-in/)
  await page.goto("/me")
  await expect(page).toHaveURL(/\/sign-in/)
})

test("a voter sees their organization, roles and groups, and no admin panel", async ({ page }) => {
  await signInAs(page, "Maya Chen", "/me/organization")
  await expect(page.getByText("First-year students")).toBeVisible()
  await expect(page.getByRole("cell", { name: "Northbridge University" })).toBeVisible()
  await page.goto("/admin/users")
  await expect(page).toHaveURL(/\/me$/)
})

test("an admin creates a faculty, a nested group with a member, and a role on it", async ({ page }) => {
  const faculty = `Faculty ${stamp}`
  const group = `Society ${stamp}`
  await signInAs(page, "Priya Raman", "/admin/faculties")
  await page.getByRole("button", { name: "New faculty" }).click()
  await page.getByLabel("Name").fill(faculty)
  await page.getByRole("button", { name: "Create faculty" }).click()
  await expect(page.getByRole("listitem").filter({ hasText: faculty })).toBeVisible()

  await page.getByRole("link", { name: "Groups" }).click()
  await page.getByRole("button", { name: "New group" }).click()
  await page.getByLabel("Name").fill(group)
  await page.getByRole("dialog").getByRole("combobox").nth(1).click()
  await page.getByRole("option", { name: "Students", exact: true }).click()
  await page.getByRole("button", { name: "Create group" }).click()
  await page.getByRole("button", { name: new RegExp(group) }).click()
  await expect(page.getByText("inside Students")).toBeVisible()
  await page.getByRole("combobox", { name: "Add a member" }).click()
  await page.getByRole("option", { name: /Sam Patel/ }).click()
  await expect(page.getByRole("button", { name: `Remove Sam Patel from ${group}` })).toBeVisible()

  await page.getByRole("link", { name: "Role assignments" }).click()
  await page.getByRole("button", { name: "Assign role" }).click()
  await page.getByRole("dialog").getByRole("combobox").first().click()
  await page.getByRole("option", { name: group }).click()
  await page.getByRole("dialog").getByRole("combobox").nth(1).click()
  await page.getByRole("option", { name: "Observer" }).click()
  await page.getByRole("button", { name: "Assign", exact: true }).click()
  const revoke = page.getByRole("button", { name: `Remove Observer from ${group}` })
  await expect(revoke).toBeVisible()
  await revoke.click()
  await expect(revoke).toHaveCount(0)
})

test("an admin invites a user and removes them", async ({ page }) => {
  const email = `guest.${stamp}@northbridge.example`
  await signInAs(page, "Priya Raman", "/admin/users")
  await page.getByRole("button", { name: "Invite user" }).click()
  await page.getByLabel("Full name").fill("Guest Tester")
  await page.getByLabel("Email").fill(email)
  await page.getByRole("button", { name: "Send invitation" }).click()
  const row = page.getByRole("row").filter({ hasText: email })
  await expect(row.getByText("Voter")).toBeVisible()
  await row.getByRole("button", { name: "Remove Guest Tester" }).click()
  await page.getByRole("button", { name: "Remove user" }).click()
  await expect(row).toHaveCount(0)
})

test("a faculty admin sees only the faculty", async ({ page }) => {
  await signInAs(page, "Elena Novak", "/admin/users")
  await expect(page.getByText("maya.chen@northbridge.example")).toBeVisible()
  await expect(page.getByText("priya.raman@northbridge.example")).toHaveCount(0)
})

test("the plan changes and changes back", async ({ page }) => {
  await signInAs(page, "Tom Becker", "/admin/license")
  await expect(page.getByRole("button", { name: "Current plan" })).toBeVisible()
  for (const plan of ["Town Hall", "Show of Hands"]) {
    await page.getByRole("button", { name: new RegExp(`grade to ${plan}`) }).click()
    await page.getByRole("button", { name: "Change plan" }).click()
    await expect(page.getByText(`Plan changed to ${plan}`)).toBeVisible()
    await page.reload()
    await expect(page.getByText(plan, { exact: true }).first()).toBeVisible()
    await expect(page.getByRole("button", { name: new RegExp(`grade to ${plan}`) })).toHaveCount(0)
  }
})

test("sign-up creates an organization that the platform administrator sees", async ({ page }) => {
  const organization = `College ${stamp}`
  await page.goto("/sign-up")
  await page.getByLabel("Organization").fill(organization)
  await page.getByLabel("Your name").fill("Nadia Example")
  await page.getByLabel("Email").fill(`nadia.${stamp}@college.example`)
  await page.getByLabel("Password").fill("short")
  await page.getByRole("button", { name: "Create organization" }).click()
  await expect(page.getByText("Use at least 12 characters")).toBeVisible()
  await page.getByLabel("Password").fill("a-long-demo-password")
  await page.getByRole("button", { name: "Create organization" }).click()
  await expect(page.getByRole("heading", { name: "Your organization is ready" })).toBeVisible()

  await signInAs(page, "Platform Administrator", "/product/tenants")
  await page.getByRole("textbox").fill(organization)
  await expect(page.getByRole("link", { name: new RegExp(organization) })).toBeVisible()
  await page.goto("/product/users")
  await expect(page.getByText(`nadia.${stamp}@college.example`)).toBeVisible()
})
