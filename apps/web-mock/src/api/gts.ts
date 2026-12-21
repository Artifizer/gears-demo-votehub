// GTS identifiers of the types and plugins the UI sends (docs/arch/authorization.md).

export const USER_TYPE = "gts.cf.core.am.user.v1~"
export const USER_GROUP_TYPE = "gts.cf.core.rg.group.v1~cf.core.am.user_group.v1~"
export const ORGANIZATION_TYPE = "gts.cf.core.am.tenant_type.v1~vh.votehub.admin.organization.v1~"
export const DEPARTMENT_TYPE = "gts.cf.core.am.tenant_type.v1~vh.votehub.admin.department.v1~"

/** The voting method plugin of each kind of question. */
export const VOTING_METHOD = {
  single: "gts.cf.toolkit.plugins.plugin.v1~vh.votehub.methods.voting_method.v1~vh.votehub.methods.single_choice.v1",
  multiple: "gts.cf.toolkit.plugins.plugin.v1~vh.votehub.methods.voting_method.v1~vh.votehub.methods.multiple_choice.v1",
  rating: "gts.cf.toolkit.plugins.plugin.v1~vh.votehub.methods.voting_method.v1~vh.votehub.methods.rating.v1",
} as const
