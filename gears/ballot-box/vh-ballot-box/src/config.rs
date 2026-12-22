//! Configuration of the Ballot Box gear (`gears.ballot-box.config`).

use serde::Deserialize;
use toolkit_macros::ExpandVars;
use uuid::Uuid;

/// Shortest accepted `sealing_key`.
const MIN_KEY_LENGTH: usize = 32;

/// Ballot Box settings.
#[derive(Clone, Default, Deserialize, ExpandVars)]
#[serde(default, deny_unknown_fields)]
pub struct BallotBoxConfig {
    /// Root tenant, the home of the service identity.
    pub root_tenant_id: Uuid,
    /// The identity the gear publishes events with; `access.bootstrap_assignments` gives
    /// it `ballot_service` at the root tenant.
    pub service_subject_id: Uuid,
    /// Encrypts the secret ballots of running elections (ADR-0006): a long random text, as
    /// `${VARIABLE}`, kept outside the database and its backups. Elections that are running
    /// when it changes cannot be counted.
    #[expand_vars]
    pub sealing_key: String,
}

impl std::fmt::Debug for BallotBoxConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("BallotBoxConfig")
            .field("root_tenant_id", &self.root_tenant_id)
            .field("service_subject_id", &self.service_subject_id)
            .field("sealing_key", &"<redacted>")
            .finish()
    }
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
        anyhow::ensure!(
            self.sealing_key.len() >= MIN_KEY_LENGTH,
            "ballot-box.sealing_key needs at least {MIN_KEY_LENGTH} characters"
        );
        Ok(())
    }
}
