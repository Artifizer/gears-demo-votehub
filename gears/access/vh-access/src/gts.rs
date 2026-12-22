//! GTS documents the Access gear owns, published to Types Registry before any gear's
//! `init`: the role assignment resource type with its permissions, and VoteHub's tenant
//! types (docs/arch/multi-tenancy.md).

use authz_resolver_sdk::AuthZResolverPluginSpecV1;
use toolkit::gts::PluginV1;
use toolkit::gts_publication::GtsPublicationInputs;
use vh_gear_support::GtsFile;

use crate::config::AccessConfig;

/// The files under `schemas/`.
pub const FILES: &[GtsFile] = vh_gear_support::gts_files![
    "schemas/instances/gts.cf.toolkit.authz.permission.v1~vh.votehub.access.role_assignment_create.v1.json",
    "schemas/instances/gts.cf.toolkit.authz.permission.v1~vh.votehub.access.role_assignment_delete.v1.json",
    "schemas/instances/gts.cf.toolkit.authz.permission.v1~vh.votehub.access.role_assignment_list.v1.json",
    "schemas/types/gts.cf.core.am.tenant_type.v1~vh.votehub.admin.department.v1~.schema.json",
    "schemas/types/gts.cf.core.am.tenant_type.v1~vh.votehub.admin.organization.v1~.schema.json",
    "schemas/types/gts.vh.votehub.access.role_assignment.v1~.schema.json",
];

/// Instance segment of the `AuthZ` Resolver plugin.
pub const PLUGIN_INSTANCE: &str = "vh.votehub.access.authz_plugin.v1";

/// The `entities` function of `gts_publication(..)`.
///
/// # Errors
/// A schema file or the gear's configuration is invalid.
pub fn documents(
    inputs: &GtsPublicationInputs<'_>,
) -> anyhow::Result<Vec<(::gts::GtsId, serde_json::Value)>> {
    let config: AccessConfig = inputs.config_or_default()?;
    let mut documents = vh_gear_support::documents(FILES)?;
    let (id, document) = PluginV1::<AuthZResolverPluginSpecV1>::build_registration(
        PLUGIN_INSTANCE,
        config.vendor,
        config.priority,
    )?;
    documents.push((::gts::GtsId::try_new(id.as_ref())?, document));
    Ok(documents)
}

#[cfg(test)]
#[path = "gts_tests.rs"]
mod gts_tests;
