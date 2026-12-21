//! Configuration of the Licensing gear (`gears.licensing.config`): the plan catalog.
//!
//! Without a `catalog` the plans of PRD §10.1 apply; a deployment that sells other
//! limits or prices lists all three plans.

use serde::Deserialize;
use vh_licensing_sdk::models::{Limits, Plan, PlanId};

/// Licensing settings.
#[derive(Debug, Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct LicensingConfig {
    /// The plans, cheapest first.
    pub catalog: Vec<Plan>,
    /// The plan of new accounts.
    pub default_plan: PlanId,
}

impl Default for LicensingConfig {
    fn default() -> Self {
        Self {
            catalog: vec![
                plan(
                    PlanId::ShowOfHands,
                    "Show of Hands",
                    "Try it with one group",
                    (25, 1, false),
                    0,
                ),
                plan(
                    PlanId::TownHall,
                    "Town Hall",
                    "For a faculty or association",
                    (200, 2, true),
                    4_900,
                ),
                plan(
                    PlanId::Referendum,
                    "Referendum",
                    "For a whole university",
                    (10_000, 10, true),
                    29_900,
                ),
            ],
            default_plan: PlanId::ShowOfHands,
        }
    }
}

fn plan(
    id: PlanId,
    name: &str,
    positioning: &str,
    (voters_per_election, active_elections, secret_ballots): (u32, u32, bool),
    list_price_cents: u32,
) -> Plan {
    Plan {
        id,
        name: name.to_owned(),
        positioning: positioning.to_owned(),
        limits: Limits {
            voters_per_election,
            active_elections,
            secret_ballots,
        },
        list_price_cents,
    }
}

impl LicensingConfig {
    /// Checks the catalog: every plan once, no zero limit.
    ///
    /// # Errors
    /// The first broken rule; the server does not start with a broken catalog.
    pub fn validate(&self) -> anyhow::Result<()> {
        for id in [PlanId::ShowOfHands, PlanId::TownHall, PlanId::Referendum] {
            let count = self.catalog.iter().filter(|plan| plan.id == id).count();
            anyhow::ensure!(
                count == 1,
                "licensing.catalog: plan {id:?} is listed {count} times, expected once"
            );
        }
        for plan in &self.catalog {
            anyhow::ensure!(
                plan.limits.voters_per_election > 0 && plan.limits.active_elections > 0,
                "licensing.catalog: plan {:?} has a zero limit",
                plan.id
            );
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "config_tests.rs"]
mod config_tests;
