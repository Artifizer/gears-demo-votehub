//! Configuration of the Product Admin gear (`gears.product-admin.config`).

use std::time::Duration;

use serde::Deserialize;
use uuid::Uuid;

/// Product Admin settings.
#[derive(Debug, Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ProductAdminConfig {
    /// Root tenant, the home of the service identity and of the product roles.
    pub root_tenant_id: Uuid,
    /// The identity the gear finishes interrupted changes with;
    /// `access.bootstrap_assignments` gives it `product_admin_service` at the root tenant.
    pub service_subject_id: Uuid,
    /// How often changes without an outcome are looked for, and how old they are by then.
    pub audit_reconcile_interval_secs: u32,
}

impl Default for ProductAdminConfig {
    fn default() -> Self {
        Self {
            root_tenant_id: Uuid::nil(),
            service_subject_id: Uuid::nil(),
            audit_reconcile_interval_secs: 30,
        }
    }
}

impl ProductAdminConfig {
    /// Checks the settings the gear cannot run without.
    ///
    /// # Errors
    /// The first invalid setting.
    pub fn validate(&self) -> anyhow::Result<()> {
        anyhow::ensure!(
            !self.root_tenant_id.is_nil(),
            "product-admin.root_tenant_id is required"
        );
        anyhow::ensure!(
            !self.service_subject_id.is_nil(),
            "product-admin.service_subject_id is required"
        );
        anyhow::ensure!(
            self.audit_reconcile_interval_secs > 0,
            "product-admin.audit_reconcile_interval_secs must be at least 1"
        );
        Ok(())
    }

    /// See [`Self::audit_reconcile_interval_secs`].
    #[must_use]
    pub fn audit_reconcile_interval(&self) -> Duration {
        Duration::from_secs(self.audit_reconcile_interval_secs.into())
    }
}
