//! The role matrix (docs/arch/authorization.md §4): which role may perform which action
//! on which resource type. Pure data: where a role applies is the decision's job
//! ([`super::decision`]).

use toolkit_gts::gts_id;
use toolkit_macros::domain_model;
use vh_access_sdk::models::Role;

/// A role as the decision point knows it: the public roles, and the identity of the
/// services that provision tenants, which only configuration can assign.
#[domain_model]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Grantee {
    /// A role of the contract.
    Role(Role),
    /// Onboarding and the demo seed: creates tenants, users, groups, assignments and
    /// licences in any tenant.
    PlatformOperator,
}

impl Grantee {
    /// The grantee of a configuration name.
    #[must_use]
    pub fn parse(name: &str) -> Option<Self> {
        if name == "platform_operator" {
            Some(Self::PlatformOperator)
        } else {
            Role::parse(name).map(Self::Role)
        }
    }

    /// Whether it reaches into self-managed tenants. Only grantees of the root tenant
    /// do (VH-ROLE-004).
    #[must_use]
    pub const fn crosses_barriers(self) -> bool {
        match self {
            Self::Role(role) => role.is_product(),
            Self::PlatformOperator => true,
        }
    }
}

/// A tenant of Account Management.
pub const TENANT: &str = gts_id!("cf.core.am.tenant.v1~");
/// A user of Account Management.
pub const USER: &str = gts_id!("cf.core.am.user.v1~");
const GROUP: &str = gts_id!("cf.core.rg.group.v1~");
const MEMBERSHIP: &str = gts_id!("cf.core.rg.group_membership.v1~");
const ASSIGNMENT: &str = gts_id!("vh.votehub.access.role_assignment.v1~");
const INVITATION: &str = gts_id!("vh.votehub.onboarding.invitation.v1~");
const ELECTION: &str = gts_id!("vh.votehub.elections.election.v1~");
const ELIGIBILITY: &str = gts_id!("vh.votehub.elections.eligibility.v1~");
const BALLOT_FORM: &str = gts_id!("vh.votehub.ballot_box.ballot_form.v1~");
const BALLOT: &str = gts_id!("vh.votehub.ballot_box.ballot.v1~");
const PARTICIPATION: &str = gts_id!("vh.votehub.ballot_box.participation.v1~");
const TURNOUT: &str = gts_id!("vh.votehub.results.turnout.v1~");
const RESULT: &str = gts_id!("vh.votehub.results.result.v1~");
const OVERVIEW: &str = gts_id!("vh.votehub.results.overview.v1~");
const EXPORT: &str = gts_id!("vh.votehub.results.export.v1~");
const WEBHOOK: &str = gts_id!("vh.votehub.notifications.webhook.v1~");
const DELIVERY: &str = gts_id!("vh.votehub.notifications.delivery.v1~");
const MESSAGE: &str = gts_id!("vh.votehub.notifications.message.v1~");
const CATALOG: &str = gts_id!("vh.votehub.licensing.catalog.v1~");
const LICENSE: &str = gts_id!("vh.votehub.licensing.license.v1~");
const AUDIT: &str = gts_id!("vh.votehub.audit.record.v1~");

/// Whether it is an admin resource type of VoteHub: namespace `admin` of the package
/// (docs/arch/product-administration.md §2.2).
fn is_admin_resource(resource_type: &str) -> bool {
    gts::GtsId::try_new(resource_type).is_ok_and(|id| {
        matches!(id.segments(), [only] if (only.vendor(), only.package(), only.namespace())
            == ("vh", "votehub", "admin"))
    })
}

type Rule = (&'static str, &'static [&'static str]);

/// Any signed-in user, in the user's own tenant.
const ANY_USER: &[Rule] = &[(CATALOG, &["get"]), (PARTICIPATION, &["list"])];

const TENANT_ADMIN: &[Rule] = &[
    (TENANT, &["read", "list_children", "create", "update"]),
    (USER, &["list", "create", "update", "delete"]),
    (GROUP, &["list", "get", "create", "update", "delete"]),
    (MEMBERSHIP, &["list", "create", "delete"]),
    (ASSIGNMENT, &["list", "create", "delete"]),
    (INVITATION, &["create"]),
    (ELECTION, ELECTION_STAFF),
    (ELIGIBILITY, &["get", "list"]),
    (BALLOT_FORM, &["get"]),
    (TURNOUT, &["get"]),
    (RESULT, &["get", "get_unreleased"]),
    (OVERVIEW, &["get"]),
    (EXPORT, &["create"]),
    (WEBHOOK, &["list", "get", "configure"]),
    (DELIVERY, &["list"]),
    (MESSAGE, &["list"]),
    (LICENSE, &["get", "update"]),
    (AUDIT, &["list"]),
];

const ELECTION_STAFF: &[&str] = &[
    "list",
    "get",
    "create",
    "update",
    "delete",
    "schedule",
    "unschedule",
    "open",
    "close",
    "release",
];

/// Election managers also read users and groups, to send an election to a group.
/// Collections narrow the election rows in phase 7 (docs/arch/authorization.md §2.2).
const ELECTION_MANAGER: &[Rule] = &[
    (TENANT, &["read", "list_children"]),
    (USER, &["list"]),
    (GROUP, &["list", "get"]),
    (MEMBERSHIP, &["list"]),
    (ELECTION, ELECTION_STAFF),
    (ELIGIBILITY, &["get", "list"]),
    (BALLOT_FORM, &["get"]),
    (TURNOUT, &["get"]),
    (RESULT, &["get", "get_unreleased"]),
    (OVERVIEW, &["get"]),
    (EXPORT, &["create"]),
    (LICENSE, &["get"]),
];

const VOTER: &[Rule] = &[
    (ELECTION, &["list_eligible", "get_eligible"]),
    (BALLOT_FORM, &["get"]),
    (BALLOT, &["cast"]),
    (RESULT, &["get"]),
];

const OBSERVER: &[Rule] = &[
    (TENANT, &["read", "list_children"]),
    (ELECTION, &["list", "get"]),
    (ELIGIBILITY, &["get"]),
    (TURNOUT, &["get"]),
    (RESULT, &["get", "get_unreleased"]),
    (OVERVIEW, &["get"]),
    (LICENSE, &["get"]),
];

const AUDITOR: &[Rule] = &[
    (TENANT, &["read", "list_children"]),
    (ELECTION, &["list", "get"]),
    (RESULT, &["get"]),
    (DELIVERY, &["list"]),
    (MESSAGE, &["list"]),
    (AUDIT, &["list"]),
];

/// The product roles read the platform's tenants and users directly (ADR-0003); all
/// other cross-tenant access is through the admin resource types.
const PRODUCT_READ: &[Rule] = &[(TENANT, &["read", "list_children"]), (USER, &["list"])];

const PLATFORM_OPERATOR: &[Rule] = &[
    (
        TENANT,
        &["read", "list_children", "create", "update", "delete"],
    ),
    (USER, &["list", "create", "update", "delete"]),
    (GROUP, &["list", "get", "create", "update", "delete"]),
    (MEMBERSHIP, &["list", "create", "delete"]),
    (ASSIGNMENT, &["list", "create", "delete"]),
    (LICENSE, &["get", "update"]),
];

/// Whether the grantee may perform `action` on `resource_type` where it applies.
#[must_use]
pub fn permits(grantee: Grantee, resource_type: &str, action: &str) -> bool {
    let rules = match grantee {
        Grantee::PlatformOperator => PLATFORM_OPERATOR,
        Grantee::Role(Role::TenantAdmin) => TENANT_ADMIN,
        Grantee::Role(Role::ElectionManager) => ELECTION_MANAGER,
        Grantee::Role(Role::Voter) => VOTER,
        Grantee::Role(Role::Observer) => OBSERVER,
        Grantee::Role(Role::Auditor) => AUDITOR,
        Grantee::Role(role @ (Role::ProductAdmin | Role::ProductSupport)) => {
            if is_admin_resource(resource_type) {
                return match action {
                    "describe" | "list" | "get" => true,
                    "update" => role == Role::ProductAdmin,
                    _ => false,
                };
            }
            PRODUCT_READ
        }
    };
    matches(rules, resource_type, action)
}

/// Whether every signed-in user may perform the action in their own tenant.
#[must_use]
pub fn permits_any_user(resource_type: &str, action: &str) -> bool {
    matches(ANY_USER, resource_type, action)
}

fn matches(rules: &[Rule], resource_type: &str, action: &str) -> bool {
    rules
        .iter()
        .any(|(resource, actions)| *resource == resource_type && actions.contains(&action))
}

#[cfg(test)]
#[path = "policy_tests.rs"]
mod policy_tests;
