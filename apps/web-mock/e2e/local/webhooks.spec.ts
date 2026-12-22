// The Webhooks page against a real server: a webhook is added, tried, given a new secret
// and told about an election. The endpoint runs here and checks every signature.

import { createHmac } from "node:crypto"
import { createServer, type Server } from "node:http"

import { expect, test, type Page } from "@playwright/test"

const stamp = `${Date.now().toString(36)}${process.pid.toString(36)}`
const SECRETS = ["first-secret-of-the-browser", "second-secret-of-the-browser"]
/** config/dev.yaml, as testing/e2e/web_server.py changes it, trusts this origin. */
const PORT = 8189

let endpoint: Server
const received: { path: string; secret?: string; type: string; test: boolean }[] = []

test.beforeAll(async () => {
  endpoint = createServer((request, response) => {
    let body = ""
    request.on("data", (part) => (body += part))
    request.on("end", () => {
      const { "webhook-id": id, "webhook-timestamp": at, "webhook-signature": signature } = request.headers
      const secret = SECRETS.find((s) => `v1,${createHmac("sha256", s).update(`${id}.${at}.${body}`).digest("base64")}` === signature)
      const event = JSON.parse(body)
      received.push({ path: request.url ?? "", secret, type: event.type, test: event.test })
      response.writeHead(204).end()
    })
  })
  await new Promise<void>((ready) => endpoint.listen(PORT, "127.0.0.1", ready))
})

test.afterAll(() => {
  endpoint.close()
})

async function signInAs(page: Page, name: string, path: string) {
  await page.goto(path)
  await page.getByRole("button", { name: new RegExp(name) }).click()
}

test("an admin adds a webhook, tries it, rotates its secret and deletes it", async ({ page }) => {
  const name = `Portal ${stamp}`
  await signInAs(page, "Priya Raman", "/admin/webhooks")
  await expect(page.getByRole("main").getByText("Mock", { exact: true })).toHaveCount(0)
  await page.getByRole("button", { name: "Add webhook" }).click()
  const dialog = page.getByRole("dialog")
  await dialog.getByLabel("Name").fill(name)
  await dialog.getByLabel("Signing secret").fill(SECRETS[0])
  // The server refuses hosts of its own network.
  await dialog.getByLabel("Endpoint URL").fill("https://127.0.0.1/hooks")
  await dialog.getByRole("button", { name: "Add webhook" }).click()
  await expect(page.getByText("not an address of the public internet")).toBeVisible()
  await dialog.getByLabel("Endpoint URL").fill(`http://127.0.0.1:${PORT}/${stamp}`)
  await dialog.getByRole("button", { name: "Add webhook" }).click()
  const card = page.locator("[data-slot=card]").filter({ hasText: `/${stamp}` }).first()
  await expect(card.getByText(name)).toBeVisible()

  await card.getByRole("button", { name: "Send test delivery" }).click()
  await expect(page.getByText(`Test delivered to ${name}`)).toBeVisible()
  const row = page.getByRole("row").filter({ hasText: name })
  await expect(row.filter({ hasText: "Test delivery" }).getByText("204")).toBeVisible()

  await card.getByRole("button", { name: `Rotate the secret of ${name}` }).click()
  await dialog.getByLabel("Signing secret").fill(SECRETS[1])
  await dialog.getByRole("button", { name: "Rotate secret" }).click()
  await expect(dialog).toHaveCount(0)
  await card.getByRole("button", { name: "Send test delivery" }).click()
  await expect(row).toHaveCount(2)
  expect(received.filter((r) => r.path === `/${stamp}`).map((r) => [r.secret, r.test])).toEqual(SECRETS.map((s) => [s, true]))

  await card.getByRole("button", { name: `Delete ${name}` }).click()
  await page.getByRole("button", { name: "Delete webhook" }).click()
  await expect(card).toHaveCount(0)
  await expect(row).toHaveCount(2)
})
