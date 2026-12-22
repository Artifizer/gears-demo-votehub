// Plans and limits that the screens know without asking; the server checks them.

import { accountOf } from "./directory"
import type { Plan } from "./types"

export const plans: Plan[] = [
  { id: "show_of_hands", name: "Show of Hands", price: 0, votersPerElection: 25, activeElections: 1, secretBallots: false, tagline: "For clubs and small committees" },
  { id: "town_hall", name: "Town Hall", price: 49, votersPerElection: 200, activeElections: 2, secretBallots: true, tagline: "For a unit or association" },
  { id: "referendum", name: "Referendum", price: 299, votersPerElection: 10_000, activeElections: 10, secretBallots: true, tagline: "For a whole organization" },
]

export function planOf(tenantId: string): Plan {
  const id = accountOf(tenantId)?.plan ?? "show_of_hands"
  return plans.find((p) => p.id === id) ?? plans[0]
}

/** The shortest signing secret Notification Manager takes. */
export const SECRET_LENGTH = 16

/** The shortest reason Product Admin takes. */
export const REASON_LENGTH = 10
