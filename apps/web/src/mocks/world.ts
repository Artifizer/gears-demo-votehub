// Joins the real organizations and groups with the mocked elections. The mocks keep their
// records in memory; once a user is signed in for real, this module moves the demo elections
// to the real organizations.

import { directory, replace } from "@/api/directory"
import { isLive } from "@/api/mode"

import { audit, collections, groupRoles, webhooks } from "./admin-data"
import { elections, participations } from "./data"
import { productAudit } from "./product-api"

const NORTHBRIDGE = "6e6f7274-6862-4000-8000-000000000001"
const ENGINEERING = "6e6f7274-6862-4000-8000-000000000002"
const SCIENCES = "6e6f7274-6862-4000-8000-000000000003"
const SOUTHGATE = "736f7574-6867-4000-8000-000000000001"
const LAW = "736f7574-6867-4000-8000-000000000002"

/** Tenants of the mock seed → the ones of config/demo-data.json. */
const TENANTS: Record<string, string> = {
  northbridge: NORTHBRIDGE,
  "nb-eng": ENGINEERING,
  "nb-sci": SCIENCES,
  "nb-arts": SCIENCES,
  southgate: SOUTHGATE,
  "sg-law": LAW,
  "sg-med": LAW,
}

const group = (n: number) => `67726f75-7000-4000-8000-0000000000${String(n).padStart(2, "0")}`
const GROUPS: Record<string, string> = {
  "g-nb-students": group(1),
  "g-arts-students": group(1),
  "g-nb-council": group(1),
  "g-eng-students": group(2),
  "g-nb-staff": group(3),
  "g-eng-staff": group(3),
  "g-sg-students": group(11),
  "g-sg-law": group(11),
}

/** Demo users → the persona of the mock seed whose votes and collections they take over. */
const PERSONAS: Record<string, string> = {
  "nb.voter1": "u-vera",
  "nb.manager": "u-marcus",
  "nb.admin": "u-tara",
  "nb.voter2": "u-victor",
  "sg.admin": "u-tom",
}

let moved = false

function moveSeed() {
  if (moved) return
  moved = true
  const real = (id: string) => TENANTS[id] ?? id
  const realGroups = (ids: string[]) => [...new Set(ids.map((id) => GROUPS[id] ?? id))]
  for (const e of elections) {
    e.tenantId = real(e.tenantId)
    e.groupIds = realGroups(e.groupIds)
  }
  for (const record of [...collections, ...webhooks, ...audit]) record.tenantId = real(record.tenantId)
  for (const record of productAudit) record.resourceId = real(record.resourceId)
  if (isLive("account-management")) replace(directory, [])
  for (const u of directory) {
    u.tenantId = real(u.tenantId)
    u.groupIds = realGroups(u.groupIds)
  }
  for (const r of groupRoles) {
    r.tenantId = real(r.tenantId)
    r.groupId = GROUPS[r.groupId] ?? r.groupId
  }
}

/** Gives the signed-in user the votes and collections of a persona. */
export function adopt(username: string, userId: string): void {
  moveSeed()
  const persona = PERSONAS[username]
  const votes = persona ? participations[persona] : undefined
  if (persona && votes) {
    participations[userId] ??= votes
    delete participations[persona]
  }
  for (const c of collections) c.managerIds = c.managerIds.map((id) => (id === persona ? userId : id))
}
