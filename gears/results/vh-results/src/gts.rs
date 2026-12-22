//! GTS documents the Results Engine gear owns, published to Types Registry before any gear's
//! `init` (DESIGN §6.3, §11.1).

use toolkit::gts_publication::GtsPublicationInputs;
use toolkit_gts::gts_id;
use vh_gear_support::GtsFile;
use vh_gear_support::admin::AdminType;

/// The files under `schemas/`.
pub const FILES: &[GtsFile] = vh_gear_support::gts_files![
    "schemas/instances/gts.cf.core.events.topic.v1~vh.votehub.results.live.v1.json",
    "schemas/instances/gts.cf.core.events.topic.v1~vh.votehub.results.outcomes.v1.json",
    "schemas/instances/gts.cf.toolkit.authz.permission.v1~vh.votehub.admin.result_get.v1.json",
    "schemas/instances/gts.cf.toolkit.authz.permission.v1~vh.votehub.admin.result_list.v1.json",
    "schemas/instances/gts.cf.toolkit.authz.permission.v1~vh.votehub.results.export_create.v1.json",
    "schemas/instances/gts.cf.toolkit.authz.permission.v1~vh.votehub.results.overview_get.v1.json",
    "schemas/instances/gts.cf.toolkit.authz.permission.v1~vh.votehub.results.result_get.v1.json",
    "schemas/instances/gts.cf.toolkit.authz.permission.v1~vh.votehub.results.result_get_unreleased.v1.json",
    "schemas/instances/gts.cf.toolkit.authz.permission.v1~vh.votehub.results.turnout_get.v1.json",
    "schemas/instances/gts.cf.toolkit.plugins.plugin.v1~vh.votehub.admin.resource_provider.v1~vh.votehub.results.admin_provider.v1.json",
    "schemas/types/gts.cf.core.events.event.v1~vh.votehub.results.public_tally_updated.v1~.schema.json",
    "schemas/types/gts.cf.core.events.event.v1~vh.votehub.results.reconciled.v1~.schema.json",
    "schemas/types/gts.cf.core.events.event.v1~vh.votehub.results.released_to_voter.v1~.schema.json",
    "schemas/types/gts.cf.core.events.event.v1~vh.votehub.results.tally_updated.v1~.schema.json",
    "schemas/types/gts.cf.core.events.event.v1~vh.votehub.results.turnout_updated.v1~.schema.json",
    "schemas/types/gts.vh.votehub.admin.result.v1~.schema.json",
    "schemas/types/gts.vh.votehub.results.export.v1~.schema.json",
    "schemas/types/gts.vh.votehub.results.overview.v1~.schema.json",
    "schemas/types/gts.vh.votehub.results.result.v1~.schema.json",
    "schemas/types/gts.vh.votehub.results.turnout.v1~.schema.json",
];

/// The admin resource type of an election's results
/// (docs/arch/product-administration.md §2.2).
pub const ADMIN_RESULT: AdminType = AdminType {
    type_id: gts_id!("vh.votehub.admin.result.v1~"),
    display_name: "Results",
    fields: &[
        "election_id",
        "stage",
        "participated",
        "turnout_percent",
        "quorum_met",
        "released_at",
    ],
    details: &[
        "eligible",
        "ballots",
        "counted",
        "closed_at",
        "reconciled_at",
        "updated_at",
    ],
    editable: &[],
    searchable: &[],
    filterable: &["released_at", "updated_at"],
};

/// GTS namespace of the gear: names its admin provider instance.
pub const NAMESPACE: &str = "results";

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
