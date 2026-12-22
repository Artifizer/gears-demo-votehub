//! GTS documents the Product Admin gear owns, published to Types Registry before any gear's
//! `init` (docs/arch/product-administration.md).

use toolkit::gts_publication::GtsPublicationInputs;
use toolkit_gts::gts_id;
use vh_gear_support::GtsFile;
use vh_gear_support::admin::AdminType;

/// The files under `schemas/`.
pub const FILES: &[GtsFile] = vh_gear_support::gts_files![
    "schemas/instances/gts.cf.toolkit.authz.permission.v1~vh.votehub.admin.audit_record_get.v1.json",
    "schemas/instances/gts.cf.toolkit.authz.permission.v1~vh.votehub.admin.audit_record_list.v1.json",
    "schemas/instances/gts.cf.toolkit.authz.permission.v1~vh.votehub.admin.overview_get.v1.json",
    "schemas/instances/gts.cf.toolkit.authz.permission.v1~vh.votehub.admin.registry_describe.v1.json",
    "schemas/instances/gts.cf.toolkit.authz.permission.v1~vh.votehub.audit.record_list.v1.json",
    "schemas/instances/gts.cf.toolkit.plugins.plugin.v1~vh.votehub.admin.resource_provider.v1~vh.votehub.admin.admin_provider.v1.json",
    "schemas/types/gts.vh.votehub.admin.audit_record.v1~.schema.json",
    "schemas/types/gts.vh.votehub.admin.overview.v1~.schema.json",
    "schemas/types/gts.vh.votehub.admin.registry.v1~.schema.json",
    "schemas/types/gts.vh.votehub.audit.record.v1~.schema.json",
];

/// The admin resource type of the audit (docs/arch/product-administration.md §3.4).
pub const ADMIN_AUDIT_RECORD: AdminType = AdminType {
    type_id: gts_id!("vh.votehub.admin.audit_record.v1~"),
    display_name: "Admin audit",
    fields: &[
        "at",
        "actor_id",
        "target_type",
        "target_label",
        "outcome",
        "reason",
    ],
    details: &["action", "target_id", "changes", "error"],
    editable: &[],
    searchable: &["target_label", "reason"],
    filterable: &["at", "actor_id", "target_type", "target_id", "outcome"],
};

/// GTS namespace of the gear: names its admin provider instance.
pub const NAMESPACE: &str = "admin";

/// The `entities` function of `gts_publication(..)`.
///
/// # Errors
/// A schema file is invalid (caught by the unit tests first).
pub fn documents(
    _inputs: &GtsPublicationInputs<'_>,
) -> anyhow::Result<Vec<(::gts::GtsId, serde_json::Value)>> {
    all_documents()
}

/// The gear's files and the provider plugin type of the SDK, which Product Admin
/// publishes for every gear's provider instance.
///
/// # Errors
/// A schema file is invalid (caught by the unit tests first).
pub fn all_documents() -> anyhow::Result<Vec<(::gts::GtsId, serde_json::Value)>> {
    let mut documents = vh_gear_support::documents(FILES)?;
    documents.extend(vh_gear_support::documents(&[
        vh_product_admin_sdk::PROVIDER_TYPE_FILE,
    ])?);
    Ok(documents)
}

#[cfg(test)]
#[path = "gts_tests.rs"]
mod gts_tests;
