// The longer text of a question: written in Markdown, previewed, and read by a voter.

import { expect, test, type Page } from "@playwright/test"

const title = `Budget ${Date.now().toString(36)}`
const DETAILS = `# Background

The board proposes **two budgets**. Read the [full proposal](https://example.org/budget).

| Budget | Cost |
| ------ | ---- |
| Small  | 10   |

<script>window.injected = true</script><img src="https://tracker.example/raw.png">

![A chart](https://tracker.example/chart.png) and [a trap](javascript:alert(1))`

async function expectRendered(page: Page) {
  const text = page.locator("[data-slot=markdown]")
  await expect(text.locator("strong", { hasText: "two budgets" })).toBeVisible()
  await expect(text.getByRole("heading", { name: "Background", level: 3 })).toBeVisible()
  await expect(text.getByRole("cell", { name: "Small" })).toBeVisible()
  const link = text.getByRole("link", { name: "full proposal" })
  await expect(link).toHaveAttribute("href", "https://example.org/budget")
  await expect(link).toHaveAttribute("target", "_blank")
  await expect(link).toHaveAttribute("rel", /noopener/)
  // No HTML runs and nothing loads from other sites: an image becomes a link.
  await expect(text.locator("script, img")).toHaveCount(0)
  await expect(text.getByRole("link", { name: "A chart" })).toBeVisible()
  await expect(text.getByText("a trap")).toBeVisible()
  await expect(text.locator('a[href^="javascript"]')).toHaveCount(0)
  expect(await page.evaluate(() => "injected" in window)).toBe(false)
}

test("a manager explains a question in Markdown and a voter reads it", async ({ browser }) => {
  const manager = await (await browser.newContext()).newPage()
  await manager.goto("/admin/elections/new")
  await manager.getByRole("button", { name: /Marcus Okafor/ }).click()
  await manager.getByLabel("Title").fill(title)
  await manager.getByLabel("Question 1", { exact: true }).fill("Which budget do you support?")
  await manager.getByLabel("Details of question 1").fill(DETAILS)
  await manager.getByRole("tab", { name: "Preview" }).click()
  await expectRendered(manager)
  await manager.getByRole("tab", { name: "Write" }).click()
  await expect(manager.getByLabel("Details of question 1")).toHaveValue(DETAILS)
  await manager.getByLabel("Option 1", { exact: true }).fill("Small")
  await manager.getByLabel("Option 2", { exact: true }).fill("Large")
  await manager.getByText("Students", { exact: true }).click()
  await manager.getByRole("button", { name: "Save draft" }).click()
  await expect(manager.getByRole("heading", { name: title, level: 1 })).toBeVisible()
  await manager.getByRole("tab", { name: "Ballot" }).click()
  await expectRendered(manager)

  await manager.goto("/admin/elections")
  await manager.getByRole("button", { name: `Actions for ${title}` }).click()
  await manager.getByRole("menuitem", { name: "Schedule" }).click()
  const row = manager.getByRole("row").filter({ hasText: title })
  await expect(row.getByText("Scheduled")).toBeVisible()
  await manager.getByRole("button", { name: `Actions for ${title}` }).click()
  await manager.getByRole("menuitem", { name: "Open now" }).click()
  await manager.getByRole("button", { name: "Open voting" }).click()
  await expect(row.getByText("0 / 3")).toBeVisible()

  const voter = await (await browser.newContext()).newPage()
  await voter.goto("/me")
  await voter.getByRole("button", { name: /Vera Chen/ }).click()
  await voter.locator("[data-slot=card]").filter({ hasText: title }).getByRole("link", { name: /Vote now/ }).click()
  await voter.getByRole("button", { name: "Start voting" }).click()
  await expectRendered(voter)
})
