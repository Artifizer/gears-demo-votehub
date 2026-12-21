//! Configuration of the Access gear (`gears.access.config`).

use authz_resolver_sdk::plugin_api::BatchConcurrencyConfig;
use serde::Deserialize;
use uuid::Uuid;

/// Access settings.
#[derive(Debug, Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct AccessConfig {
    /// Vendor the `AuthZ` Resolver selects its plugin by.
    pub vendor: String,
    /// Plugin priority; the lowest wins.
    pub priority: i16,
    /// Limits of batch evaluation.
    pub batch: BatchConcurrencyConfig,
    /// Assignments that exist without a database row: product administrators and the
    /// service identities that provision tenants. They cannot be withdrawn through the
    /// API.
    pub bootstrap_assignments: Vec<BootstrapAssignment>,
}

/// An assignment made by configuration.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BootstrapAssignment {
    /// User or service subject id.
    pub subject_id: Uuid,
    /// Tenant the role is assigned at.
    pub tenant_id: Uuid,
    /// `product_admin`, `product_support`, `platform_operator` or a tenant role.
    pub role: String,
}

impl Default for AccessConfig {
    fn default() -> Self {
        Self {
            vendor: "constructorfabric".to_owned(),
            priority: 10,
            batch: BatchConcurrencyConfig::default(),
            bootstrap_assignments: Vec::new(),
        }
    }
}
