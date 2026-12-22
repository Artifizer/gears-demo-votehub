// GTS identifiers of the types and plugins the UI sends (docs/arch/authorization.md).

export const USER_TYPE = "gts.cf.core.am.user.v1~"
export const USER_GROUP_TYPE = "gts.cf.core.rg.group.v1~cf.core.am.user_group.v1~"
export const COLLECTION_TYPE = "gts.cf.core.rg.group.v1~vh.votehub.elections.collection.v1~"
export const ORGANIZATION_TYPE = "gts.cf.core.am.tenant_type.v1~vh.votehub.admin.organization.v1~"
export const DEPARTMENT_TYPE = "gts.cf.core.am.tenant_type.v1~vh.votehub.admin.department.v1~"

/** The voting method plugin of each kind of question. */
export const VOTING_METHOD = {
  single: "gts.cf.toolkit.plugins.plugin.v1~vh.votehub.methods.voting_method.v1~vh.votehub.methods.single_choice.v1",
  multiple: "gts.cf.toolkit.plugins.plugin.v1~vh.votehub.methods.voting_method.v1~vh.votehub.methods.multiple_choice.v1",
  rating: "gts.cf.toolkit.plugins.plugin.v1~vh.votehub.methods.voting_method.v1~vh.votehub.methods.rating.v1",
} as const

/** Event topics a browser listens to, and their event types (docs/arch/events-and-live-updates.md §5). */
export const LIVE_TOPIC = "gts.cf.core.events.topic.v1~vh.votehub.results.live.v1"
export const INVITATIONS_TOPIC = "gts.cf.core.events.topic.v1~vh.votehub.elections.invitations.v1"
export const OUTCOMES_TOPIC = "gts.cf.core.events.topic.v1~vh.votehub.results.outcomes.v1"
export const TURNOUT_UPDATED = "gts.cf.core.events.event.v1~vh.votehub.results.turnout_updated.v1~"
export const TALLY_UPDATED = "gts.cf.core.events.event.v1~vh.votehub.results.tally_updated.v1~"
export const PUBLIC_TALLY_UPDATED = "gts.cf.core.events.event.v1~vh.votehub.results.public_tally_updated.v1~"
export const INVITED = "gts.cf.core.events.event.v1~vh.votehub.elections.invited.v1~"
export const RELEASED_TO_VOTER = "gts.cf.core.events.event.v1~vh.votehub.results.released_to_voter.v1~"

/** Event types a webhook can ask for, by the names people read. */
export const WEBHOOK_EVENT = {
  "election.opened": "gts.cf.core.events.event.v1~vh.votehub.elections.opened.v1~",
  "election.closed": "gts.cf.core.events.event.v1~vh.votehub.elections.closed.v1~",
  "results.released": "gts.cf.core.events.event.v1~vh.votehub.elections.released.v1~",
} as const

/** Resource types of the VoteHub gears, as their admin-resource registrations name them. */
export const RESOURCE_TYPE = {
  election: "gts.vh.votehub.admin.election.v1~",
  collection: "gts.cf.core.rg.group.v1~vh.votehub.elections.collection.v1~",
  result: "gts.vh.votehub.admin.result.v1~",
  webhook: "gts.vh.votehub.admin.webhook_endpoint.v1~",
  license: "gts.vh.votehub.admin.account_plan.v1~",
} as const
