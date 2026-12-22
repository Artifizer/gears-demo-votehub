//! GTS documents the Licensing gear owns, published to Types Registry before any gear's
//! `init` (DESIGN §6.3, §6.6, §11.1).

use toolkit::gts_publication::GtsPublicationInputs;
use toolkit_gts::gts_id;
use vh_gear_support::GtsFile;
use vh_gear_support::admin::AdminType;

/// The files under `schemas/`.
pub const FILES: &[GtsFile] = vh_gear_support::gts_files![
    "schemas/instances/gts.cf.core.events.topic.v1~vh.votehub.licensing.plans.v1.json",
    "schemas/instances/gts.cf.toolkit.authz.permission.v1~vh.votehub.admin.account_plan_get.v1.json",
    "schemas/instances/gts.cf.toolkit.authz.permission.v1~vh.votehub.admin.account_plan_list.v1.json",
    "schemas/instances/gts.cf.toolkit.authz.permission.v1~vh.votehub.admin.account_plan_update.v1.json",
    "schemas/instances/gts.cf.toolkit.authz.permission.v1~vh.votehub.licensing.catalog_get.v1.json",
    "schemas/instances/gts.cf.toolkit.authz.permission.v1~vh.votehub.licensing.license_allocate.v1.json",
    "schemas/instances/gts.cf.toolkit.authz.permission.v1~vh.votehub.licensing.license_get.v1.json",
    "schemas/instances/gts.cf.toolkit.authz.permission.v1~vh.votehub.licensing.license_update.v1.json",
    "schemas/instances/gts.cf.toolkit.plugins.plugin.v1~vh.votehub.admin.resource_provider.v1~vh.votehub.licensing.admin_provider.v1.json",
    "schemas/types/gts.cf.core.events.event.v1~vh.votehub.licensing.plan_changed.v1~.schema.json",
    "schemas/types/gts.cf.core.lic.res.v1~vh.votehub.elections.secret_ballots.v1~.schema.json",
    "schemas/types/gts.vh.votehub.admin.account_plan.v1~.schema.json",
    "schemas/types/gts.vh.votehub.licensing.catalog.v1~.schema.json",
    "schemas/types/gts.vh.votehub.licensing.license.v1~.schema.json",
];

/// The admin resource type of an account's plan
/// (docs/arch/product-administration.md §2.2).
pub const ADMIN_ACCOUNT_PLAN: AdminType = AdminType {
    type_id: gts_id!("vh.votehub.admin.account_plan.v1~"),
    display_name: "Account plans",
    fields: &[
        "plan_id",
        "voters_per_election",
        "active_elections",
        "secret_ballots",
        "active_elections_used",
        "changed_at",
    ],
    details: &["overrides"],
    editable: &["plan_id", "overrides"],
    searchable: &["plan_id"],
    filterable: &["plan_id", "changed_at"],
};

/// GTS namespace of the gear: names its admin provider instance.
pub const NAMESPACE: &str = "licensing";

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
