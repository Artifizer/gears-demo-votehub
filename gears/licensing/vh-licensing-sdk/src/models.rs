//! Models of the Licensing contract (DESIGN §7.6, PRD §10).
//!
//! Field names are the JSON names; timestamps are RFC 3339 UTC.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

/// A plan of the catalog (PRD §10.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum PlanId {
    /// Free tier, the default of new accounts.
    ShowOfHands,
    /// For a faculty or association.
    TownHall,
    /// For a whole university.
    Referendum,
}

/// Limits and features of a plan, or of an account with its overrides.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct Limits {
    /// Voters per election (`voters_per_election`).
    pub voters_per_election: u32,
    /// Elections scheduled or open at once (`active_elections`).
    pub active_elections: u32,
    /// Whether secret ballots are available (`secret_ballots`).
    pub secret_ballots: bool,
}

/// A plan as the catalog lists it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct Plan {
    /// Plan id.
    pub id: PlanId,
    /// Display name.
    pub name: String,
    /// Positioning line.
    pub positioning: String,
    /// Limits and features.
    pub limits: Limits,
    /// Illustrative list price in US cents per month (no payment is taken).
    pub list_price_cents: u32,
}

/// The plan catalog.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct Catalog {
    /// Plans, cheapest first.
    pub plans: Vec<Plan>,
}

/// Usage of one metric against its limit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct Usage {
    /// Elections scheduled or open now.
    pub active_elections: u32,
}

/// The licence of an account (top-level tenant).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct License {
    /// The account's tenant id.
    pub account_id: Uuid,
    /// Plan held.
    pub plan: PlanId,
    /// Effective limits: the plan's values plus overrides.
    pub limits: Limits,
    /// Names of the limits a product admin overrode (shown as "custom").
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub overridden: Vec<String>,
    /// Current usage.
    pub usage: Usage,
    /// When the plan was last assigned; absent while the account is on the default plan
    /// without an assignment.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub changed_at: Option<DateTime<Utc>>,
}

/// A plan switch (self-service, no payment).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct PlanChange {
    /// Plan to switch to.
    pub plan: PlanId,
}

/// A new account to license, from Onboarding.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct NewAccount {
    /// The new account's tenant id.
    pub account_id: Uuid,
}

/// An election that is scheduled or open, and so counts against `active_elections`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct ActiveElection {
    /// Tenant that owns the election; its account pays the unit.
    pub tenant_id: Uuid,
    /// Election id: the same election never takes a second unit.
    pub election_id: Uuid,
}

// `OperationBuilder` accepts only DTOs marked as API DTOs; the derives above do the
// work, these are tag traits.
mod api_dto_markers {
    use toolkit::api::api_dto::{RequestApiDto, ResponseApiDto};

    use super::{ActiveElection, Catalog, License, NewAccount, PlanChange};

    impl RequestApiDto for PlanChange {}
    impl RequestApiDto for ActiveElection {}
    impl RequestApiDto for NewAccount {}
    impl ResponseApiDto for Catalog {}
    impl ResponseApiDto for License {}
}
