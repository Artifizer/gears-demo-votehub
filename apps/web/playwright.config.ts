import { defineConfig, devices } from "@playwright/test"

// `local`: the built UI against a server that knows the demo users by fixed tokens
// (testing/e2e/web_server.py), no Docker. `launcher`: the running desktop launcher (`make demo-accounts`)
// with Keycloak and Mailpit. `mock`: `npm run dev:mock`, without a server. All use the installed Chrome when PW_CHANNEL=chrome.
const LOCAL = "http://localhost:4173"
const MOCK = "http://localhost:4174"
const launcher = process.env.WEB_URL ?? "http://localhost:8068"
const desktop = { ...devices["Desktop Chrome"], channel: process.env.PW_CHANNEL }

export default defineConfig({
  testDir: "./e2e",
  // The demo organization is shared: tests of one file build on each other's order.
  fullyParallel: false,
  workers: process.env.CI ? 1 : 2,
  forbidOnly: !!process.env.CI,
  retries: 0,
  reporter: process.env.CI ? [["list"], ["html", { open: "never" }]] : "list",
  use: { trace: "retain-on-failure" },
  projects: [
    { name: "local", testMatch: /local\/.*\.spec\.ts/, use: { ...desktop, baseURL: LOCAL } },
    { name: "mock", testMatch: /e2e\/mock\/.*\.spec\.ts/, use: { ...desktop, baseURL: MOCK } },
    { name: "launcher", testMatch: /launcher\/.*\.spec\.ts/, use: { ...desktop, baseURL: launcher } },
  ],
  webServer: process.argv.some((a) => a.includes("launcher"))
    ? undefined
    : [
        {
          command: "python3 testing/e2e/web_server.py",
          cwd: "../..",
          url: "http://127.0.0.1:8188/cf/readyz",
          gracefulShutdown: { signal: "SIGTERM", timeout: 10_000 },
          timeout: 60_000,
        },
        {
          command: "npm run build && npx vite preview --strictPort",
          env: { VOTEHUB_API: "http://127.0.0.1:8188" },
          url: LOCAL,
          timeout: 120_000,
        },
        { command: "npm run dev:mock -- --port 4174 --strictPort", url: MOCK, timeout: 60_000 },
      ],
})
