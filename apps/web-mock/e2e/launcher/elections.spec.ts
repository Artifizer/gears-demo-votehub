// An election in the desktop launcher: the same steps as on the test server, on Postgres
// and with Keycloak's sign-in.

import { expect, test } from "@playwright/test"

import { runElection } from "../election-flow.js"

for (const secret of [false, true]) test(`a voter votes in ${secret ? "a secret" : "an open"} election`, async ({ browser }) => {
  await runElection(browser, async (page, who, path) => {
    await page.goto("/sign-in")
    await page.getByRole("button", { name: "Sign in", exact: true }).click()
    await page.getByLabel(/username or email|^email$/i).fill(who === "manager" ? "nb.manager" : "nb.voter1")
    await page.locator("input[name=password]").fill("votehub-demo")
    await page.getByRole("button", { name: /sign in/i }).click()
    await expect(page).toHaveURL(/\/(me|admin)/)
    await page.goto(path)
  }, secret)
})
