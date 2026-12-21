//! GTS identifiers owned or used by Ballot Box (DESIGN §6.3, §11.1) and the PEP actions
//! of its resource types (docs/arch/authorization.md §4).

use toolkit_gts::gts_id;

/// Resource type of a cast ballot (PEP `cast`).
pub const BALLOT_TYPE: &str = gts_id!("vh.votehub.ballot_box.ballot.v1~");
/// Resource type of the ballot form a voter fills in (PEP `get`).
pub const BALLOT_FORM_TYPE: &str = gts_id!("vh.votehub.ballot_box.ballot_form.v1~");
/// Resource type of a voter's participation record (PEP `list`).
pub const PARTICIPATION_TYPE: &str = gts_id!("vh.votehub.ballot_box.participation.v1~");
/// Resource type of the sealed ballots Results Engine counts (PEP `count`, `list`).
pub const SEALED_BALLOT_TYPE: &str = gts_id!("vh.votehub.ballot_box.sealed_ballot.v1~");

/// Topic of accepted ballots (no choices in the payload).
pub const BALLOTS_TOPIC: &str = gts_id!("cf.core.events.topic.v1~vh.votehub.ballot_box.ballots.v1");

/// Event types of the ballots topic.
pub mod events {
    use toolkit_gts::gts_id;

    /// A ballot was accepted: participation counted, choices sealed.
    pub const ACCEPTED: &str =
        gts_id!("cf.core.events.event.v1~vh.votehub.ballot_box.accepted.v1~");
}

/// Consumer group of Ballot Box (election lifecycle events).
pub const CONSUMER_GROUP: &str =
    gts_id!("cf.core.events.consumer_group.v1~vh.votehub.ballot_box.intake.v1");

/// PEP actions of the Ballot Box resource types.
pub mod actions {
    /// Voter: cast a ballot.
    pub const CAST: &str = "cast";
    /// Voter: read the ballot form.
    pub const GET: &str = "get";
    /// Voter: list own participations; Results Engine: list sealed ballots.
    pub const LIST: &str = "list";
    /// Results Engine: count ballots.
    pub const COUNT: &str = "count";
}
