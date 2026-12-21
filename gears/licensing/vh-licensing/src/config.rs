//! Configuration of the Licensing gear (`gears.licensing.config`).

use serde::Deserialize;

/// Licensing settings. Phase 5 reads none; they arrive with the implementation (phase 7).
#[derive(Debug, Clone, Default, Deserialize)]
#[allow(
    clippy::empty_structs_with_brackets,
    reason = "deserialized from the `config: {}` map of the gear"
)]
pub struct LicensingConfig {}
