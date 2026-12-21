//! Configuration of the Election Manager gear (`gears.elections.config`).

use serde::Deserialize;

/// Election Manager settings. Phase 5 reads none; the scheduler interval and the
/// licence defaults arrive with the implementation (phase 7).
#[derive(Debug, Clone, Default, Deserialize)]
#[allow(
    clippy::empty_structs_with_brackets,
    reason = "deserialized from the `config: {}` map of the gear"
)]
pub struct ElectionsConfig {}
