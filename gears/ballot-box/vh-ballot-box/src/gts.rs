//! GTS documents the Ballot Box gear owns, published to Types Registry before any gear's
//! `init` (DESIGN §6.3, §11.1).

use toolkit::gts_publication::GtsPublicationInputs;
use toolkit_gts::gts_id;
use vh_gear_support::GtsFile;
use vh_gear_support::admin::AdminType;

/// The files under `schemas/`.
pub const FILES: &[GtsFile] = vh_gear_support::gts_files![
    "schemas/instances/gts.cf.core.events.topic.v1~vh.votehub.ballot_box.ballots.v1.json",
    "schemas/instances/gts.cf.toolkit.authz.permission.v1~vh.votehub.admin.ballot_counter_get.v1.json",
    "schemas/instances/gts.cf.toolkit.authz.permission.v1~vh.votehub.admin.ballot_counter_list.v1.json",
    "schemas/instances/gts.cf.toolkit.authz.permission.v1~vh.votehub.ballot_box.ballot_cast.v1.json",
    "schemas/instances/gts.cf.toolkit.authz.permission.v1~vh.votehub.ballot_box.ballot_form_get.v1.json",
    "schemas/instances/gts.cf.toolkit.authz.permission.v1~vh.votehub.ballot_box.participation_list.v1.json",
    "schemas/instances/gts.cf.toolkit.authz.permission.v1~vh.votehub.ballot_box.sealed_ballot_count.v1.json",
    "schemas/instances/gts.cf.toolkit.authz.permission.v1~vh.votehub.ballot_box.sealed_ballot_list.v1.json",
    "schemas/instances/gts.cf.toolkit.plugins.plugin.v1~vh.votehub.admin.resource_provider.v1~vh.votehub.ballot_box.admin_provider.v1.json",
    "schemas/types/gts.cf.core.events.event.v1~vh.votehub.ballot_box.accepted.v1~.schema.json",
    "schemas/types/gts.vh.votehub.admin.ballot_counter.v1~.schema.json",
    "schemas/types/gts.vh.votehub.ballot_box.ballot.v1~.schema.json",
    "schemas/types/gts.vh.votehub.ballot_box.ballot_form.v1~.schema.json",
    "schemas/types/gts.vh.votehub.ballot_box.participation.v1~.schema.json",
    "schemas/types/gts.vh.votehub.ballot_box.sealed_ballot.v1~.schema.json",
];

/// The admin resource type of an election's ballot counter
/// (docs/arch/product-administration.md §2.2).
pub const ADMIN_BALLOT_COUNTER: AdminType = AdminType {
    type_id: gts_id!("vh.votehub.admin.ballot_counter.v1~"),
    display_name: "Ballot counters",
    fields: &["election_id", "accepted", "voter_limit"],
    details: &[],
    editable: &[],
    searchable: &[],
    filterable: &["accepted"],
};

/// GTS namespace of the gear: names its admin provider instance.
pub const NAMESPACE: &str = "ballot_box";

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
