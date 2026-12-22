// Which APIs are real and which are mocked, per gear (plan phase 6.1). The default is
// what the server implements; `VITE_API_<GEAR>=mock|live` changes one gear and
// `VITE_API_MODE=mock` turns every gear, and sign-in, into a mock that needs no server.

export type Gear =
  | "access"
  | "account-management"
  | "licensing"
  | "onboarding"
  | "resource-group"
  | "elections"
  | "ballot-box"
  | "results"
  | "notifications"
  | "product-admin"

type Mode = "mock" | "live"

const env = import.meta.env as Record<string, string | undefined>

export const ALL_MOCK = env.VITE_API_MODE === "mock"

function mode(gear: Gear): Mode {
  if (!__MOCKS__) return "live"
  if (ALL_MOCK) return "mock"
  // Results are of real elections only.
  if (gear === "results" && mode("elections") === "mock") return "mock"
  return env[`VITE_API_${gear.replace("-", "_").toUpperCase()}`] === "mock" ? "mock" : "live"
}

export const isMock = (gear: Gear): boolean => mode(gear) === "mock"
export const isLive = (gear: Gear): boolean => mode(gear) === "live"

/** Whether there are audit records to show: only sample ones, until the platform has an audit gear. */
export const HAS_AUDIT = __MOCKS__

/** Whether managers can see how many voted: the Results Engine counts it. */
export const COUNTS_TURNOUT = isMock("elections") || isLive("results")
