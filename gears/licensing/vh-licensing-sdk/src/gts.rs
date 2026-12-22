//! GTS identifiers owned or used by Licensing (DESIGN §6.3, §6.6, §11.1) and the PEP
//! actions of its resource types (docs/arch/authorization.md §4).

use toolkit_gts::gts_id;

/// Resource type of the plan catalog.
pub const CATALOG_TYPE: &str = gts_id!("vh.votehub.licensing.catalog.v1~");
/// Resource type of an account's licence.
pub const LICENSE_TYPE: &str = gts_id!("vh.votehub.licensing.license.v1~");

/// Licensed resource (feature) of secret ballots, checked through the License Resolver.
pub const SECRET_BALLOTS_FEATURE: &str =
    gts_id!("cf.core.lic.res.v1~vh.votehub.elections.secret_ballots.v1~");

/// Topic of plan changes.
pub const PLANS_TOPIC: &str = gts_id!("cf.core.events.topic.v1~vh.votehub.licensing.plans.v1");

/// Event types of the plans topic.
pub mod events {
    use toolkit_gts::gts_id;

    /// An account's plan changed (subject: the account's tenant).
    pub const PLAN_CHANGED: &str =
        gts_id!("cf.core.events.event.v1~vh.votehub.licensing.plan_changed.v1~");
}

/// PEP actions of the Licensing resource types.
pub mod actions {
    /// Read the catalog or a licence.
    pub const GET: &str = "get";
    /// Change an account's plan.
    pub const UPDATE: &str = "update";
    /// Take or return units of a limit; services only.
    pub const ALLOCATE: &str = "allocate";
}
