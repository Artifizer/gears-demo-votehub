//! Configuration of the Product Admin gear (`gears.product-admin.config`).

use serde::Deserialize;

/// Product Admin settings. Phase 5 reads none; they arrive with the implementation (phase 7).
#[derive(Debug, Clone, Default, Deserialize)]
#[allow(
    clippy::empty_structs_with_brackets,
    reason = "deserialized from the `config: {}` map of the gear"
)]
pub struct ProductAdminConfig {}
