// Import from GitHub against a real server. GitHub itself is a stand-in that runs here and
// answers the one GraphQL query of vh-onboarding.

import { createServer, type Server } from "node:http"

import { expect, test, type Page } from "@playwright/test"

const stamp = `${Date.now().toString(36)}${process.pid.toString(36)}`
/** config/dev.yaml, as testing/e2e/web_server.py changes it, asks this address. */
const PORT = 8194
const TOKEN = "token-of-the-browser-test"

const person = (databaseId: number, login: string, name: string | null, email = "") => ({
  databaseId,
  login,
  name,
  email,
  organizationVerifiedDomainEmails: [],
})
const MEMBERS = [
  person(1, "ada-byte", "Ada Okafor", `ada.${stamp}@example.org`),
  person(2, "hidden-hal", "Hal Hidden"),
  person(3, "tara-allen", "Tara Allen", "tara.allen@northbridge.example"),
]

let github: Server

test.beforeAll(async () => {
  github = createServer((request, response) => {
    let body = ""
    request.on("data", (part) => (body += part))
    request.on("end", () => {
      const { variables } = JSON.parse(body)
      const members = { pageInfo: { hasNextPage: false, endCursor: null }, nodes: variables.byTeam ? MEMBERS.slice(0, 1) : MEMBERS }
      const organization = variables.byTeam ? { team: { members } } : { membersWithRole: members }
      const known = request.headers.authorization === `Bearer ${TOKEN}`
      response.writeHead(known ? 200 : 401, { "content-type": "application/json" })
      response.end(JSON.stringify(known ? { data: { organization } } : { message: "Bad credentials" }))
    })
  })
  await new Promise<void>((ready) => github.listen(PORT, "127.0.0.1", ready))
})

test.afterAll(() => {
  github.close()
})

async function open(page: Page) {
  await page.goto("/admin/users")
  await page.getByRole("button", { name: /Tara Allen/ }).click()
  await page.getByRole("button", { name: "Import from GitHub" }).click()
  return page.getByRole("dialog")
}

test("an admin imports members of a GitHub organization", async ({ page }) => {
  const dialog = await open(page)
  await dialog.getByLabel("GitHub organization").fill("octo-org")
  await dialog.getByLabel("GitHub access token").fill("a-wrong-token")
  await dialog.getByRole("button", { name: "Find members" }).click()
  await expect(dialog.getByRole("alert")).toContainText(/token/i)
  // A refused GitHub token must not end the VoteHub session.
  await dialog.getByLabel("GitHub access token").fill(TOKEN)
  await dialog.getByRole("button", { name: "Find members" }).click()

  await expect(dialog.getByRole("heading", { name: "Choose whom to invite" })).toBeVisible()
  await expect(dialog.getByRole("listitem").filter({ hasText: "tara-allen" })).toContainText("Already in VoteHub")
  await expect(dialog.getByRole("checkbox", { name: "Invite tara-allen" })).toBeDisabled()
  // Only those with an email are chosen; entering one chooses the person too.
  await expect(dialog.getByRole("checkbox", { name: "Invite ada-byte" })).toBeChecked()
  await expect(dialog.getByRole("checkbox", { name: "Invite hidden-hal" })).not.toBeChecked()
  await dialog.getByLabel("Email of hidden-hal").fill(`hal.${stamp}@example.org`)
  await expect(dialog.getByRole("checkbox", { name: "Invite hidden-hal" })).toBeChecked()
  await dialog.getByRole("button", { name: "Invite 2 people" }).click()

  await expect(dialog.getByRole("heading", { name: "2 of 2 invited" })).toBeVisible()
  await dialog.getByRole("button", { name: "Done" }).click()
  await expect(page.getByRole("row").filter({ hasText: `ada.${stamp}@example.org` })).toBeVisible()
  await expect(page.getByRole("row").filter({ hasText: `hal.${stamp}@example.org` })).toBeVisible()

  // The next import knows who has been invited.
  await page.getByRole("button", { name: "Import from GitHub" }).click()
  await expect(dialog.getByLabel("GitHub access token")).toHaveValue("")
  await dialog.getByLabel("GitHub organization").fill("octo-org")
  await dialog.getByLabel("Team").fill("voters")
  await dialog.getByLabel("GitHub access token").fill(TOKEN)
  await dialog.getByRole("button", { name: "Find members" }).click()
  await expect(dialog.getByRole("listitem")).toHaveCount(1)
  await expect(dialog.getByRole("listitem")).toContainText("Already in VoteHub")
  await expect(dialog.getByRole("button", { name: "Invite 0 people" })).toBeDisabled()
})
