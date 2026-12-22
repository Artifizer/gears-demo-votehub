//! GTS documents the Election Manager owns (DESIGN §6.6, §11.1), published to Types
//! Registry before any gear's `init`: the election and eligibility resource types, the
//! election-collection Resource Group type and its membership schema, the lifecycle and
//! invitations topics with their event types, and the permissions of its resource
//! types.

use toolkit::gts_publication::GtsPublicationInputs;
use toolkit_gts::gts_id;
use vh_gear_support::GtsFile;
use vh_gear_support::admin::AdminType;

/// The files under `schemas/`.
pub const FILES: &[GtsFile] = vh_gear_support::gts_files![
    "schemas/instances/gts.cf.core.events.topic.v1~vh.votehub.elections.invitations.v1.json",
    "schemas/instances/gts.cf.core.events.topic.v1~vh.votehub.elections.lifecycle.v1.json",
    "schemas/instances/gts.cf.toolkit.authz.permission.v1~vh.votehub.admin.election_get.v1.json",
    "schemas/instances/gts.cf.toolkit.authz.permission.v1~vh.votehub.admin.election_list.v1.json",
    "schemas/instances/gts.cf.toolkit.authz.permission.v1~vh.votehub.admin.election_update.v1.json",
    "schemas/instances/gts.cf.toolkit.authz.permission.v1~vh.votehub.elections.election_close.v1.json",
    "schemas/instances/gts.cf.toolkit.authz.permission.v1~vh.votehub.elections.election_create.v1.json",
    "schemas/instances/gts.cf.toolkit.authz.permission.v1~vh.votehub.elections.election_delete.v1.json",
    "schemas/instances/gts.cf.toolkit.authz.permission.v1~vh.votehub.elections.election_get.v1.json",
    "schemas/instances/gts.cf.toolkit.authz.permission.v1~vh.votehub.elections.election_get_eligible.v1.json",
    "schemas/instances/gts.cf.toolkit.authz.permission.v1~vh.votehub.elections.election_list.v1.json",
    "schemas/instances/gts.cf.toolkit.authz.permission.v1~vh.votehub.elections.election_list_eligible.v1.json",
    "schemas/instances/gts.cf.toolkit.authz.permission.v1~vh.votehub.elections.election_open.v1.json",
    "schemas/instances/gts.cf.toolkit.authz.permission.v1~vh.votehub.elections.election_release.v1.json",
    "schemas/instances/gts.cf.toolkit.authz.permission.v1~vh.votehub.elections.election_schedule.v1.json",
    "schemas/instances/gts.cf.toolkit.authz.permission.v1~vh.votehub.elections.election_unschedule.v1.json",
    "schemas/instances/gts.cf.toolkit.authz.permission.v1~vh.votehub.elections.election_update.v1.json",
    "schemas/instances/gts.cf.toolkit.authz.permission.v1~vh.votehub.elections.eligibility_get.v1.json",
    "schemas/instances/gts.cf.toolkit.authz.permission.v1~vh.votehub.elections.eligibility_list.v1.json",
    "schemas/instances/gts.cf.toolkit.plugins.plugin.v1~vh.votehub.admin.resource_provider.v1~vh.votehub.elections.admin_provider.v1.json",
    "schemas/types/gts.cf.core.events.event.v1~vh.votehub.elections.closed.v1~.schema.json",
    "schemas/types/gts.cf.core.events.event.v1~vh.votehub.elections.invited.v1~.schema.json",
    "schemas/types/gts.cf.core.events.event.v1~vh.votehub.elections.opened.v1~.schema.json",
    "schemas/types/gts.cf.core.events.event.v1~vh.votehub.elections.released.v1~.schema.json",
    "schemas/types/gts.cf.core.events.event.v1~vh.votehub.elections.scheduled.v1~.schema.json",
    "schemas/types/gts.cf.core.events.event.v1~vh.votehub.elections.unscheduled.v1~.schema.json",
    "schemas/types/gts.cf.core.rg.group.v1~vh.votehub.elections.collection.v1~.schema.json",
    "schemas/types/gts.cf.core.rg.group_membership.v1~vh.votehub.elections.collection_member.v1~.schema.json",
    "schemas/types/gts.vh.votehub.admin.election.v1~.schema.json",
    "schemas/types/gts.vh.votehub.elections.election.v1~.schema.json",
    "schemas/types/gts.vh.votehub.elections.eligibility.v1~.schema.json",
];

/// The admin resource type of an election (docs/arch/product-administration.md §2.2).
pub const ADMIN_ELECTION: AdminType = AdminType {
    type_id: gts_id!("vh.votehub.admin.election.v1~"),
    display_name: "Elections",
    fields: &[
        "title",
        "kind",
        "status",
        "secrecy",
        "opens_at",
        "closes_at",
        "eligible_count",
        "voter_limit",
    ],
    details: &[
        "description",
        "results_visibility",
        "quorum_kind",
        "quorum_value",
        "collection_group_id",
        "released_at",
    ],
    editable: &["title", "description"],
    searchable: &["title"],
    filterable: &["kind", "status", "secrecy", "opens_at", "closes_at"],
};

/// GTS namespace of the gear: names its admin provider instance.
pub const NAMESPACE: &str = "elections";

/// The `entities` function of `gts_publication(..)`.
///
/// # Errors
/// A schema file is invalid (caught by the unit tests first).
pub fn documents(
    _inputs: &GtsPublicationInputs<'_>,
) -> anyhow::Result<Vec<(::gts::GtsId, serde_json::Value)>> {
    all_documents()
}

/// The gear's files and the voting-method plugin type of `vh-methods-sdk`, which
/// Election Manager publishes because it stores a method per question (ADR-0013).
///
/// # Errors
/// A schema file is invalid (caught by the unit tests first).
pub fn all_documents() -> anyhow::Result<Vec<(::gts::GtsId, serde_json::Value)>> {
    let mut documents = vh_gear_support::documents(FILES)?;
    documents.extend(vh_gear_support::documents(&[
        vh_methods_sdk::PLUGIN_TYPE_FILE,
    ])?);
    Ok(documents)
}

#[cfg(test)]
#[path = "gts_tests.rs"]
mod gts_tests;
