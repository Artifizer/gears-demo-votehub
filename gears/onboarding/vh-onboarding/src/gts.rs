//! GTS documents the Onboarding gear owns, published to Types Registry before any gear's
//! `init` (DESIGN §6.5).

use toolkit::gts_publication::GtsPublicationInputs;
use vh_gear_support::GtsFile;

/// The files under `schemas/`.
pub const FILES: &[GtsFile] = vh_gear_support::gts_files![
    "schemas/instances/gts.cf.toolkit.authz.permission.v1~vh.votehub.onboarding.invitation_create.v1.json",
    "schemas/types/gts.vh.votehub.onboarding.invitation.v1~.schema.json",
    "schemas/types/gts.vh.votehub.onboarding.signup.v1~.schema.json",
];

/// The `entities` function of `gts_publication(..)`.
///
/// # Errors
/// A schema file is invalid (caught by the unit tests first).
pub fn documents(
    _inputs: &GtsPublicationInputs<'_>,
) -> anyhow::Result<Vec<(::gts::GtsId, serde_json::Value)>> {
    vh_gear_support::documents(FILES)
}

#[cfg(test)]
#[path = "gts_tests.rs"]
mod gts_tests;
