//! Configuration of the Ballot Box gear (`gears.ballot-box.config`).

use serde::Deserialize;

/// Ballot Box settings. Phase 5 reads none; they arrive with the implementation (phase 7).
#[derive(Debug, Clone, Default, Deserialize)]
#[allow(
    clippy::empty_structs_with_brackets,
    reason = "deserialized from the `config: {}` map of the gear"
)]
pub struct BallotBoxConfig {}
