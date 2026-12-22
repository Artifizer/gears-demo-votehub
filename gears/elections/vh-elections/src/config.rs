//! Configuration of the Election Manager gear (`gears.elections.config`).

use std::time::Duration;

use serde::Deserialize;
use uuid::Uuid;

/// Election Manager settings.
#[derive(Debug, Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ElectionsConfig {
    /// Root tenant, the home of the service identity.
    pub root_tenant_id: Uuid,
    /// The identity the gear reads groups, roles and licences and publishes events with;
    /// `access.bootstrap_assignments` gives it `election_service` at the root tenant.
    pub service_subject_id: Uuid,
    /// How often elections that are due are opened and closed.
    pub scheduler_interval_secs: u64,
    /// How often the voter limits of scheduled and open elections are compared with the
    /// plan of their account.
    pub limits_interval_secs: u64,
}

impl Default for ElectionsConfig {
    fn default() -> Self {
        Self {
            root_tenant_id: Uuid::nil(),
            service_subject_id: Uuid::nil(),
            scheduler_interval_secs: 5,
            limits_interval_secs: 60,
        }
    }
}

impl ElectionsConfig {
    /// Checks the settings the gear cannot run without.
    ///
    /// # Errors
    /// The first invalid setting.
    pub fn validate(&self) -> anyhow::Result<()> {
        anyhow::ensure!(
            !self.root_tenant_id.is_nil(),
            "elections.root_tenant_id is required"
        );
        anyhow::ensure!(
            !self.service_subject_id.is_nil(),
            "elections.service_subject_id is required"
        );
        anyhow::ensure!(
            self.scheduler_interval_secs > 0 && self.limits_interval_secs > 0,
            "the intervals of elections must be at least a second"
        );
        Ok(())
    }

    /// See [`Self::scheduler_interval_secs`].
    #[must_use]
    pub fn scheduler_interval(&self) -> Duration {
        Duration::from_secs(self.scheduler_interval_secs)
    }

    /// See [`Self::limits_interval_secs`].
    #[must_use]
    pub fn limits_interval(&self) -> Duration {
        Duration::from_secs(self.limits_interval_secs)
    }
}
