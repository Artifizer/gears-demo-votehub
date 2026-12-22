//! Configuration of the Ballot Box gear (`gears.ballot-box.config`).

use serde::Deserialize;
use uuid::Uuid;

/// Ballot Box settings.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct BallotBoxConfig {
    /// Root tenant, the home of the service identity.
    pub root_tenant_id: Uuid,
    /// The identity the gear publishes events with; `access.bootstrap_assignments` gives
    /// it `ballot_service` at the root tenant.
    pub service_subject_id: Uuid,
}

impl BallotBoxConfig {
    /// Checks the settings the gear cannot run without.
    ///
    /// # Errors
    /// The first missing setting.
    pub fn validate(&self) -> anyhow::Result<()> {
        anyhow::ensure!(
            !self.root_tenant_id.is_nil(),
            "ballot-box.root_tenant_id is required"
        );
        anyhow::ensure!(
            !self.service_subject_id.is_nil(),
            "ballot-box.service_subject_id is required"
        );
        Ok(())
    }
}
