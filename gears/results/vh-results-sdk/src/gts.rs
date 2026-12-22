//! GTS identifiers owned or used by Results Engine (DESIGN §6.3, §11.1) and the PEP
//! actions of its resource types (docs/arch/authorization.md §4).

use toolkit_gts::gts_id;

/// Resource type of turnout and live state.
pub const TURNOUT_TYPE: &str = gts_id!("vh.votehub.results.turnout.v1~");
/// Resource type of results (`get` once released, `get_unreleased` before).
pub const RESULT_TYPE: &str = gts_id!("vh.votehub.results.result.v1~");
/// Resource type of the dashboard overview.
pub const OVERVIEW_TYPE: &str = gts_id!("vh.votehub.results.overview.v1~");
/// Resource type of a results export.
pub const EXPORT_TYPE: &str = gts_id!("vh.votehub.results.export.v1~");

/// Topic of live figures (short retention).
pub const LIVE_TOPIC: &str = gts_id!("cf.core.events.topic.v1~vh.votehub.results.live.v1");
/// Topic of reconciled and released outcomes.
pub const OUTCOMES_TOPIC: &str = gts_id!("cf.core.events.topic.v1~vh.votehub.results.outcomes.v1");

/// Event types of the results topics.
pub mod events {
    use toolkit_gts::gts_id;

    /// Turnout changed (live topic).
    pub const TURNOUT_UPDATED: &str =
        gts_id!("cf.core.events.event.v1~vh.votehub.results.turnout_updated.v1~");
    /// Staff tallies changed (live topic, open ballots).
    pub const TALLY_UPDATED: &str =
        gts_id!("cf.core.events.event.v1~vh.votehub.results.tally_updated.v1~");
    /// Voter-visible tallies changed (live topic, `live` visibility).
    pub const PUBLIC_TALLY_UPDATED: &str =
        gts_id!("cf.core.events.event.v1~vh.votehub.results.public_tally_updated.v1~");
    /// Results reconciled after closing (outcomes topic).
    pub const RECONCILED: &str =
        gts_id!("cf.core.events.event.v1~vh.votehub.results.reconciled.v1~");
    /// Results released, one per voter (outcomes topic).
    pub const RELEASED_TO_VOTER: &str =
        gts_id!("cf.core.events.event.v1~vh.votehub.results.released_to_voter.v1~");
}

/// Consumer group of Results Engine (ballots and election lifecycle).
pub const CONSUMER_GROUP: &str =
    gts_id!("cf.core.events.consumer_group.v1~vh.votehub.results.engine.v1");

/// PEP actions of the Results Engine resource types.
pub mod actions {
    /// Read turnout, released results or the overview.
    pub const GET: &str = "get";
    /// Read results before release.
    pub const GET_UNRELEASED: &str = "get_unreleased";
    /// Export released results.
    pub const CREATE: &str = "create";
}
