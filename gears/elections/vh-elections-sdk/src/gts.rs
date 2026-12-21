//! GTS identifiers owned or used by Election Manager (DESIGN §6.3, §6.6, §11.1) and the
//! PEP actions of its resource types (docs/arch/authorization.md §4).

use toolkit_gts::gts_id;

/// Resource type of an election (PEP) and subject type of its events.
pub const ELECTION_TYPE: &str = gts_id!("vh.votehub.elections.election.v1~");
/// Resource type of an election's eligibility (count and members).
pub const ELIGIBILITY_TYPE: &str = gts_id!("vh.votehub.elections.eligibility.v1~");

/// Resource Group type of an election collection: the unit an `election_manager` is
/// scoped to. Derived from the Resource Group base of the linked Resource Group
/// (`v1` on crates.io; docs/PLATFORM-GAPS.md PG-28).
pub const COLLECTION_GROUP_TYPE: &str =
    gts_id!("cf.core.rg.group.v1~vh.votehub.elections.collection.v1~");
/// Membership schema of an election collection: its members are elections.
pub const COLLECTION_MEMBERSHIP_TYPE: &str =
    gts_id!("cf.core.rg.group_membership.v1~vh.votehub.elections.collection_member.v1~");

/// Topic of the election lifecycle events.
pub const LIFECYCLE_TOPIC: &str =
    gts_id!("cf.core.events.topic.v1~vh.votehub.elections.lifecycle.v1");
/// Topic of the per-voter invitations.
pub const INVITATIONS_TOPIC: &str =
    gts_id!("cf.core.events.topic.v1~vh.votehub.elections.invitations.v1");

/// Event types of the lifecycle and invitations topics.
pub mod events {
    use toolkit_gts::gts_id;

    /// An election was scheduled.
    pub const SCHEDULED: &str =
        gts_id!("cf.core.events.event.v1~vh.votehub.elections.scheduled.v1~");
    /// A scheduled election went back to draft.
    pub const UNSCHEDULED: &str =
        gts_id!("cf.core.events.event.v1~vh.votehub.elections.unscheduled.v1~");
    /// An election opened; its eligibility snapshot is frozen.
    pub const OPENED: &str = gts_id!("cf.core.events.event.v1~vh.votehub.elections.opened.v1~");
    /// An election closed.
    pub const CLOSED: &str = gts_id!("cf.core.events.event.v1~vh.votehub.elections.closed.v1~");
    /// An election's results were released.
    pub const RELEASED: &str = gts_id!("cf.core.events.event.v1~vh.votehub.elections.released.v1~");
    /// A voter was invited to an open election.
    pub const INVITED: &str = gts_id!("cf.core.events.event.v1~vh.votehub.elections.invited.v1~");
}

/// Consumer group of Election Manager (results and licensing events).
pub const CONSUMER_GROUP: &str =
    gts_id!("cf.core.events.consumer_group.v1~vh.votehub.elections.manager.v1");

/// PEP actions on [`ELECTION_TYPE`].
pub mod actions {
    /// Staff: list elections.
    pub const LIST: &str = "list";
    /// Staff: read one election.
    pub const GET: &str = "get";
    /// Voter: list the elections whose snapshot holds the caller.
    pub const LIST_ELIGIBLE: &str = "list_eligible";
    /// Voter: read an election whose snapshot holds the caller.
    pub const GET_ELIGIBLE: &str = "get_eligible";
    /// Create a draft.
    pub const CREATE: &str = "create";
    /// Edit a draft.
    pub const UPDATE: &str = "update";
    /// Delete a draft.
    pub const DELETE: &str = "delete";
    /// Draft → scheduled.
    pub const SCHEDULE: &str = "schedule";
    /// Scheduled → draft.
    pub const UNSCHEDULE: &str = "unschedule";
    /// Open now.
    pub const OPEN: &str = "open";
    /// Close now.
    pub const CLOSE: &str = "close";
    /// Release reconciled results.
    pub const RELEASE: &str = "release";
}
