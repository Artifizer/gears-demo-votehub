// GTS identifiers used by the mock, written out in full so `make gts-check` can parse
// every one (AGENTS.md, "GTS identifiers").

export const ELECTION_EVENT = {
  scheduled: "gts.cf.core.events.event.v1~vh.votehub.elections.scheduled.v1~",
  opened: "gts.cf.core.events.event.v1~vh.votehub.elections.opened.v1~",
  closed: "gts.cf.core.events.event.v1~vh.votehub.elections.closed.v1~",
  reconciled: "gts.cf.core.events.event.v1~vh.votehub.elections.reconciled.v1~",
  released: "gts.cf.core.events.event.v1~vh.votehub.elections.released.v1~",
} as const

export type ElectionEventName = keyof typeof ELECTION_EVENT

/** Resource types of the VoteHub gears, as their admin-resource registrations name them. */
export const RESOURCE_TYPE = {
  election: "gts.vh.votehub.admin.election.v1~",
  collection: "gts.cf.core.rg.group.v1~vh.votehub.elections.collection.v1~",
  result: "gts.vh.votehub.admin.result.v1~",
  webhook: "gts.vh.votehub.admin.webhook_endpoint.v1~",
  license: "gts.vh.votehub.admin.account_plan.v1~",
} as const
