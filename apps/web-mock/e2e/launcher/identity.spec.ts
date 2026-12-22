// Real sign-in in the desktop launcher (`make demo-accounts`): Keycloak, its emails in Mailpit,
// self-registration, an invitation, a password reset and a social account.

import { expect, test, type APIRequestContext, type Page } from "@playwright/test"

const MAIL = process.env.MAIL_URL ?? "http://localhost:8065"
const stamp = Date.now().toString(36)
const PASSWORD = "votehub-demo"
const NEW_PASSWORD = "a-long-demo-password"

async function signIn(page: Page, username: string, password: string) {
  await page.goto("/sign-in")
  await page.getByRole("button", { name: "Sign in", exact: true }).click()
  await page.getByLabel(/username or email|^email$/i).fill(username)
  await page.locator("input[name=password]").fill(password)
  await page.getByRole("button", { name: /sign in/i }).click()
}

/** The link of the newest email to an address. */
async function mailedLink(request: APIRequestContext, to: string, subject: RegExp): Promise<string> {
  let link: string | undefined
  await expect(async () => {
    const found = (await (await request.get(`${MAIL}/api/v1/search`, { params: { query: `to:"${to}"` } })).json()) as { messages: { ID: string; Subject: string }[] }
    const mail = found.messages.find((m) => subject.test(m.Subject))
    expect(mail).toBeDefined()
    const { Text } = (await (await request.get(`${MAIL}/api/v1/message/${mail?.ID}`)).json()) as { Text: string }
    link = /https?:\/\/\S+action-token\S+/.exec(Text)?.[0]
    expect(link).toBeDefined()
  }).toPass({ timeout: 15_000 })
  return link ?? ""
}

test("a demo user signs in with a password and signs out", async ({ page }) => {
  await signIn(page, "nb.voter1", PASSWORD)
  await expect(page).toHaveURL(/\/me$/)
  await page.getByRole("button", { name: /Vera Chen/ }).click()
  await page.getByRole("menuitem", { name: "Sign out" }).click()
  await expect(page).toHaveURL(/\/sign-in/)
  await page.goto("/me")
  await expect(page).toHaveURL(/\/sign-in/)
})

test("sign-up: confirm the email, then sign in as tenant admin and invite a user", async ({ page, browser, request }) => {
  const email = `nadia.${stamp}@college.example`
  const guest = `omar.${stamp}@college.example`
  await page.goto("/sign-up")
  await page.getByLabel("Organization").fill(`College ${stamp}`)
  await page.getByLabel("Your name").fill("Nadia Example")
  await page.getByLabel("Email").fill(email)
  await page.getByLabel("Password").fill(NEW_PASSWORD)
  await page.getByRole("button", { name: "Create organization" }).click()
  await expect(page.getByRole("heading", { name: "Confirm your email" })).toBeVisible()

  await signIn(page, email, NEW_PASSWORD)
  await expect(page.getByText(/verify your email/i).first()).toBeVisible()

  const confirming = await browser.newPage()
  await confirming.goto(await mailedLink(request, email, /verify/i))
  const proceed = confirming.getByRole("link", { name: /proceed/i })
  if (await proceed.isVisible()) await proceed.click()
  await expect(confirming.getByText(/verified|updated/i).first()).toBeVisible()
  await confirming.close()

  await signIn(page, email, NEW_PASSWORD)
  await expect(page).toHaveURL(/\/me$/)
  await page.goto("/admin/users")
  await expect(page.getByText(email).first()).toBeVisible()

  await page.getByRole("button", { name: "Invite user" }).click()
  await page.getByLabel("Full name").fill("Omar Guest")
  await page.getByLabel("Email").fill(guest)
  await page.getByRole("button", { name: "Send invitation" }).click()
  await expect(page.getByRole("row").filter({ hasText: guest })).toBeVisible()

  const invited = await (await browser.newContext({ baseURL: new URL(page.url()).origin })).newPage()
  await invited.goto(await mailedLink(request, guest, /update|account|password/i))
  const start = invited.getByRole("link", { name: /proceed/i })
  if (await start.isVisible()) await start.click()
  await invited.locator("input[name=password-new]").fill(NEW_PASSWORD)
  await invited.locator("input[name=password-confirm]").fill(NEW_PASSWORD)
  await invited.getByRole("button", { name: /submit/i }).click()
  await expect(invited.getByText(/updated/i).first()).toBeVisible()
  await signIn(invited, guest, NEW_PASSWORD)
  await expect(invited).toHaveURL(/\/me$/)
})

test("a forgotten password is reset by email", async ({ page, request }) => {
  await page.goto("/sign-in")
  await page.getByRole("button", { name: "Sign in", exact: true }).click()
  await page.getByRole("link", { name: /forgot password/i }).click()
  await page.locator("input[name=username]").fill("nb.voter3")
  await page.getByRole("button", { name: /submit/i }).click()
  await page.goto(await mailedLink(request, "vincent.garcia@northbridge.example", /reset/i))
  await expect(page.locator("input[name=password-new]")).toBeVisible()
})

test("a first social sign-in creates an organization", async ({ page }) => {
  await page.goto("/sign-in")
  await page.getByRole("button", { name: "Continue with Demo social account" }).click()
  await page.locator("input[name=username]").fill("olive.octo")
  await page.locator("input[name=password]").fill(PASSWORD)
  await page.getByRole("button", { name: /sign in/i }).click()
  // On a launcher where this ran before, the account already has its organization.
  const name = page.getByRole("textbox", { name: "Organization" })
  await expect(name.or(page.getByRole("link", { name: "Role assignments" }).or(page.getByText("For you").first()))).toBeVisible()
  if (await name.isVisible()) {
    await name.fill(`Octo ${stamp}`)
    await page.getByRole("button", { name: "Create organization" }).click()
  }
  await expect(page).toHaveURL(/\/me$/)
  await page.goto("/admin/roles")
  await expect(page.getByRole("heading", { name: "Role assignments" })).toBeVisible()
  // The founder is one of the organization's users, so groups and elections can include them.
  await page.goto("/admin/users")
  await expect(page.getByRole("row").filter({ hasText: "olive.octo@" })).toBeVisible()
})

test("a computer that slept keeps the session and what was typed", async ({ page }) => {
  await page.clock.install()
  await signIn(page, "nb.manager", PASSWORD)
  await expect(page).toHaveURL(/\/me$/)
  await page.goto("/admin/elections/new")
  await page.getByLabel("Title", { exact: true }).fill("Typed before the lid closed")
  // Twice as long as an access token lives.
  await page.clock.fastForward("10:00")
  await page.getByRole("button", { name: /Marcus Okafor/ }).click()
  await expect(page.getByRole("menuitem", { name: "Sign out" })).toBeVisible()
  await page.keyboard.press("Escape")
  await expect(page.getByLabel("Title", { exact: true })).toHaveValue("Typed before the lid closed")
})
