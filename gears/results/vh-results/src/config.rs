//! Configuration of the Results Engine gear (`gears.results.config`).

use std::path::PathBuf;
use std::time::Duration;

use serde::Deserialize;
use uuid::Uuid;

/// Results Engine settings.
#[derive(Debug, Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ResultsConfig {
    /// Root tenant, the home of the service identity.
    pub root_tenant_id: Uuid,
    /// The identity the gear consumes and publishes events and reads elections and stored
    /// ballots with; `access.bootstrap_assignments` gives it `results_service` at the root
    /// tenant.
    pub service_subject_id: Uuid,
    /// The tallies of a secret election with fewer ballots are not shown (VH-ANO-013).
    pub min_secret_ballots: u64,
    /// How often the figures are compared with Election Manager and Ballot Box, for
    /// events that never arrived.
    pub sweep_interval_secs: u64,
    /// For the recovery demo (DESIGN §8.3): while this file exists the engine counts
    /// nothing, and afterwards it goes on where it stopped. Not set, it always counts.
    pub stop_file: Option<PathBuf>,
}

impl Default for ResultsConfig {
    fn default() -> Self {
        Self {
            root_tenant_id: Uuid::nil(),
            service_subject_id: Uuid::nil(),
            min_secret_ballots: 3,
            sweep_interval_secs: 15,
            stop_file: None,
        }
    }
}

impl ResultsConfig {
    /// Checks the settings the gear cannot run without.
    ///
    /// # Errors
    /// The first invalid setting.
    pub fn validate(&self) -> anyhow::Result<()> {
        anyhow::ensure!(
            !self.root_tenant_id.is_nil(),
            "results.root_tenant_id is required"
        );
        anyhow::ensure!(
            !self.service_subject_id.is_nil(),
            "results.service_subject_id is required"
        );
        anyhow::ensure!(
            self.sweep_interval_secs > 0,
            "results.sweep_interval_secs must be at least a second"
        );
        Ok(())
    }

    /// See [`Self::sweep_interval_secs`].
    #[must_use]
    pub fn sweep_interval(&self) -> Duration {
        Duration::from_secs(self.sweep_interval_secs)
    }
}
