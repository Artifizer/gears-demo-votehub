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
    /// Election Manager's own identity: reads the groups, voters and licence of any
    /// tenant and publishes its events.
    ElectionService,
    /// Ballot Box's own identity: publishes accepted ballots for any tenant.
    BallotService,
    /// Results Engine's own identity: consumes the ballots and lifecycle events of every
    /// tenant, reads elections, their voters and their stored ballots, and publishes its
    /// figures.
    ResultsService,
    /// Notification Manager's own identity: consumes the lifecycle events, invitations and
    /// outcomes of every tenant, reads elections, results and mail addresses, and keeps the
    /// signing secrets of webhooks.
    NotificationService,
    /// Product Admin's own identity: finishes changes of product administrators that were
    /// interrupted, on the admin resource types only.
    ProductAdminService,
}

impl Grantee {
    /// The grantee of a configuration name.
    #[must_use]
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "platform_operator" => Some(Self::PlatformOperator),
            "election_service" => Some(Self::ElectionService),
            "ballot_service" => Some(Self::BallotService),
            "results_service" => Some(Self::ResultsService),
            "notification_service" => Some(Self::NotificationService),
            "product_admin_service" => Some(Self::ProductAdminService),
            role => Role::parse(role).map(Self::Role),
        }
    }

    /// Whether it reaches into self-managed tenants. Only grantees of the root tenant
    /// do (VH-ROLE-004).
    #[must_use]
    pub const fn crosses_barriers(self) -> bool {
        match self {
            Self::Role(role) => role.is_product(),
            Self::PlatformOperator
            | Self::ElectionService
            | Self::BallotService
            | Self::ResultsService
            | Self::NotificationService
            | Self::ProductAdminService => true,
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
const SEALED_BALLOT: &str = gts_id!("vh.votehub.ballot_box.sealed_ballot.v1~");
const TURNOUT: &str = gts_id!("vh.votehub.results.turnout.v1~");
const RESULT: &str = gts_id!("vh.votehub.results.result.v1~");
const OVERVIEW: &str = gts_id!("vh.votehub.results.overview.v1~");
const EXPORT: &str = gts_id!("vh.votehub.results.export.v1~");
const WEBHOOK: &str = gts_id!("vh.votehub.notifications.webhook.v1~");
const DELIVERY: &str = gts_id!("vh.votehub.notifications.delivery.v1~");
const MESSAGE: &str = gts_id!("vh.votehub.notifications.message.v1~");
const CATALOG: &str = gts_id!("vh.votehub.licensing.catalog.v1~");
const LICENSE: &str = gts_id!("vh.votehub.licensing.license.v1~");
/// A secret of `CredStore`, of its type for free text.
const SECRET: &str = gts_id!("cf.core.credstore.secret.v1~cf.core.credstore.generic.v1~");
/// Acting for a tenant at Event Broker.
const EVENT_REQUEST: &str = gts_id!("cf.core.events.request.v1~");
/// Event types Election Manager publishes.
mod elections {
    use toolkit_gts::gts_id;

    pub const SCHEDULED: &str =
        gts_id!("cf.core.events.event.v1~vh.votehub.elections.scheduled.v1~");
    pub const UNSCHEDULED: &str =
        gts_id!("cf.core.events.event.v1~vh.votehub.elections.unscheduled.v1~");
    pub const OPENED: &str = gts_id!("cf.core.events.event.v1~vh.votehub.elections.opened.v1~");
    pub const CLOSED: &str = gts_id!("cf.core.events.event.v1~vh.votehub.elections.closed.v1~");
    pub const RELEASED: &str = gts_id!("cf.core.events.event.v1~vh.votehub.elections.released.v1~");
    pub const INVITED: &str = gts_id!("cf.core.events.event.v1~vh.votehub.elections.invited.v1~");
}
/// The event type Ballot Box publishes.
const BALLOT_ACCEPTED: &str = gts_id!("cf.core.events.event.v1~vh.votehub.ballot_box.accepted.v1~");
/// Event types Results Engine publishes.
mod results {
    use toolkit_gts::gts_id;

    pub const TURNOUT_UPDATED: &str =
        gts_id!("cf.core.events.event.v1~vh.votehub.results.turnout_updated.v1~");
    pub const TALLY_UPDATED: &str =
        gts_id!("cf.core.events.event.v1~vh.votehub.results.tally_updated.v1~");
    pub const PUBLIC_TALLY_UPDATED: &str =
        gts_id!("cf.core.events.event.v1~vh.votehub.results.public_tally_updated.v1~");
    pub const RECONCILED: &str =
        gts_id!("cf.core.events.event.v1~vh.votehub.results.reconciled.v1~");
    pub const RELEASED_TO_VOTER: &str =
        gts_id!("cf.core.events.event.v1~vh.votehub.results.released_to_voter.v1~");
}
/// Consumer groups of Event Broker without a name of their own.
const CONSUMER_GROUP: &str = gts_id!("cf.core.events.consumer_group.v1~");
const BALLOTS_TOPIC: &str = gts_id!("cf.core.events.topic.v1~vh.votehub.ballot_box.ballots.v1");
const LIFECYCLE_TOPIC: &str = gts_id!("cf.core.events.topic.v1~vh.votehub.elections.lifecycle.v1");
const INVITATIONS_TOPIC: &str =
    gts_id!("cf.core.events.topic.v1~vh.votehub.elections.invitations.v1");
const LIVE_TOPIC: &str = gts_id!("cf.core.events.topic.v1~vh.votehub.results.live.v1");
const OUTCOMES_TOPIC: &str = gts_id!("cf.core.events.topic.v1~vh.votehub.results.outcomes.v1");
const AUDIT: &str = gts_id!("vh.votehub.audit.record.v1~");
/// Base of every event type at the Event Broker.
const EVENT: &str = gts_id!("cf.core.events.event.v1~");

/// Whether it is a type of event, as opposed to the broker's other resources.
#[must_use]
pub fn is_event_type(resource_type: &str) -> bool {
    resource_type.len() > EVENT.len() && resource_type.starts_with(EVENT)
}

/// Event types users may subscribe to, by topic (DESIGN §8.5): browsers show them live.
/// Which of them a user hears is decided per type, never for a topic as a whole.
#[must_use]
pub fn audience_of(topic: &str) -> &'static [Audience] {
    match topic {
        LIVE_TOPIC => &[
            Audience::Role(results::TURNOUT_UPDATED),
            Audience::Role(results::TALLY_UPDATED),
            Audience::Role(results::PUBLIC_TALLY_UPDATED),
        ],
        INVITATIONS_TOPIC => &[Audience::Recipient(elections::INVITED)],
        OUTCOMES_TOPIC => &[Audience::Recipient(results::RELEASED_TO_VOTER)],
        _ => &[],
    }
}

/// Who hears an event type.
#[domain_model]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Audience {
    /// Holders of a role with `consume` on the type, where the role applies.
    Role(&'static str),
    /// The user the event is addressed to, and nobody else.
    Recipient(&'static str),
}

/// Whether it is an admin resource type of VoteHub: namespace `admin` of the package
/// (docs/arch/product-administration.md §2.2).
fn is_admin_resource(resource_type: &str) -> bool {
    gts::GtsId::try_new(resource_type).is_ok_and(|id| {
        matches!(id.segments(), [only] if (only.vendor(), only.package(), only.namespace())
            == ("vh", "votehub", "admin"))
    })
}

type Rule = (&'static str, &'static [&'static str]);

/// Any signed-in user, in the user's own tenant. The consumer group and the subscription of
/// a browser tab give access to no event: that is decided by [`audience_of`].
const ANY_USER: &[Rule] = &[
    (CATALOG, &["get"]),
    (PARTICIPATION, &["list"]),
    (CONSUMER_GROUP, &["define", "consume"]),
    (EVENT_REQUEST, &["consume"]),
];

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
    (results::TURNOUT_UPDATED, &["consume"]),
    (results::TALLY_UPDATED, &["consume"]),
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

/// Whether its rows belong to an election collection, so that a manager may be limited to
/// some of them (docs/arch/authorization.md §2.2).
#[must_use]
pub fn is_collected(resource_type: &str) -> bool {
    [
        ELECTION,
        ELIGIBILITY,
        BALLOT_FORM,
        TURNOUT,
        RESULT,
        OVERVIEW,
        EXPORT,
    ]
    .contains(&resource_type)
}

/// Election managers also read users and groups, to send an election to a group.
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
    (results::TURNOUT_UPDATED, &["consume"]),
    (results::TALLY_UPDATED, &["consume"]),
];

const VOTER: &[Rule] = &[
    (ELECTION, &["list_eligible", "get_eligible"]),
    (BALLOT_FORM, &["get"]),
    (BALLOT, &["cast"]),
    (PARTICIPATION, &["list"]),
    (RESULT, &["get"]),
    (results::PUBLIC_TALLY_UPDATED, &["consume"]),
];

const OBSERVER: &[Rule] = &[
    (TENANT, &["read", "list_children"]),
    (ELECTION, &["list", "get"]),
    (ELIGIBILITY, &["get"]),
    (TURNOUT, &["get"]),
    (RESULT, &["get", "get_unreleased"]),
    (OVERVIEW, &["get"]),
    (LICENSE, &["get"]),
    (results::TURNOUT_UPDATED, &["consume"]),
    (results::TALLY_UPDATED, &["consume"]),
];

const AUDITOR: &[Rule] = &[
    (TENANT, &["read", "list_children"]),
    (ELECTION, &["list", "get"]),
    (RESULT, &["get"]),
    (DELIVERY, &["list"]),
    (MESSAGE, &["list"]),
    (AUDIT, &["list"]),
];

/// The product roles read the platform's tenants, users, groups and role assignments
/// directly (ADR-0003); all other cross-tenant access is through the admin resource types.
const PRODUCT_READ: &[Rule] = &[
    (TENANT, &["read", "list_children"]),
    (USER, &["list"]),
    (GROUP, &["list", "get"]),
    (ASSIGNMENT, &["list"]),
];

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
    // The demo elections.
    (ELECTION, &["list", "create", "schedule", "open", "delete"]),
];

/// Topics are published under the event types of `vh_elections_sdk::gts::events`; the
/// broker also asks for the right to act for the event's tenant (`request`).
///
/// Elections are members of their collection, and an organization without a collection
/// gets one with its first election.
const ELECTION_SERVICE: &[Rule] = &[
    (GROUP, &["list", "get", "create"]),
    (MEMBERSHIP, &["list", "create", "delete"]),
    (ASSIGNMENT, &["list"]),
    (LICENSE, &["get", "allocate"]),
    (EVENT_REQUEST, &["produce"]),
    (elections::SCHEDULED, &["produce"]),
    (elections::UNSCHEDULED, &["produce"]),
    (elections::OPENED, &["produce"]),
    (elections::CLOSED, &["produce"]),
    (elections::RELEASED, &["produce"]),
    (elections::INVITED, &["produce"]),
];

const BALLOT_SERVICE: &[Rule] = &[
    (EVENT_REQUEST, &["produce"]),
    (BALLOT_ACCEPTED, &["produce"]),
];

const RESULTS_SERVICE: &[Rule] = &[
    (ELECTION, &["list", "get"]),
    (ELIGIBILITY, &["get", "list"]),
    (SEALED_BALLOT, &["count", "list"]),
    (CONSUMER_GROUP, &["define", "consume"]),
    (BALLOTS_TOPIC, CONSUME_EVERYWHERE),
    (LIFECYCLE_TOPIC, CONSUME_EVERYWHERE),
    // `consume`: its own consumer group and subscriptions, looked up, sought and streamed.
    (EVENT_REQUEST, &["produce", "consume"]),
    (results::TURNOUT_UPDATED, &["produce"]),
    (results::TALLY_UPDATED, &["produce"]),
    (results::PUBLIC_TALLY_UPDATED, &["produce"]),
    (results::RECONCILED, &["produce"]),
    (results::RELEASED_TO_VOTER, &["produce"]),
];

const NOTIFICATION_SERVICE: &[Rule] = &[
    (USER, &["list"]),
    (ELECTION, &["get"]),
    (RESULT, &["get"]),
    (SECRET, &["read", "write", "delete"]),
    (CONSUMER_GROUP, &["define", "consume"]),
    (LIFECYCLE_TOPIC, CONSUME_EVERYWHERE),
    (INVITATIONS_TOPIC, CONSUME_EVERYWHERE),
    (OUTCOMES_TOPIC, CONSUME_EVERYWHERE),
    (EVENT_REQUEST, &["consume"]),
];

/// Organizations are self-managed, so consuming their events crosses barriers.
const CONSUME_EVERYWHERE: &[&str] = &["consume", "consume_ignore_barrier"];

/// Whether the grantee may perform `action` on `resource_type` where it applies.
#[must_use]
pub fn permits(grantee: Grantee, resource_type: &str, action: &str) -> bool {
    let rules = match grantee {
        Grantee::PlatformOperator => PLATFORM_OPERATOR,
        Grantee::ElectionService => ELECTION_SERVICE,
        Grantee::BallotService => BALLOT_SERVICE,
        Grantee::ResultsService => RESULTS_SERVICE,
        Grantee::NotificationService => NOTIFICATION_SERVICE,
        Grantee::ProductAdminService => {
            return is_admin_resource(resource_type) && matches!(action, "list" | "get" | "update");
        }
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
