//! GTS documents the Notification Manager gear owns, published to Types Registry before any gear's
//! `init` (DESIGN §6.3).

use toolkit::gts_publication::GtsPublicationInputs;
use toolkit_gts::gts_id;
use vh_gear_support::GtsFile;
use vh_gear_support::admin::AdminType;

/// The files under `schemas/`.
pub const FILES: &[GtsFile] = vh_gear_support::gts_files![
    "schemas/instances/gts.cf.toolkit.authz.permission.v1~vh.votehub.admin.delivery_get.v1.json",
    "schemas/instances/gts.cf.toolkit.authz.permission.v1~vh.votehub.admin.delivery_list.v1.json",
    "schemas/instances/gts.cf.toolkit.authz.permission.v1~vh.votehub.admin.webhook_endpoint_get.v1.json",
    "schemas/instances/gts.cf.toolkit.authz.permission.v1~vh.votehub.admin.webhook_endpoint_list.v1.json",
    "schemas/instances/gts.cf.toolkit.authz.permission.v1~vh.votehub.admin.webhook_endpoint_update.v1.json",
    "schemas/instances/gts.cf.toolkit.authz.permission.v1~vh.votehub.notifications.delivery_list.v1.json",
    "schemas/instances/gts.cf.toolkit.authz.permission.v1~vh.votehub.notifications.message_list.v1.json",
    "schemas/instances/gts.cf.toolkit.authz.permission.v1~vh.votehub.notifications.webhook_configure.v1.json",
    "schemas/instances/gts.cf.toolkit.authz.permission.v1~vh.votehub.notifications.webhook_get.v1.json",
    "schemas/instances/gts.cf.toolkit.authz.permission.v1~vh.votehub.notifications.webhook_list.v1.json",
    "schemas/instances/gts.cf.toolkit.plugins.plugin.v1~vh.votehub.admin.resource_provider.v1~vh.votehub.notifications.admin_provider.v1.json",
    "schemas/types/gts.vh.votehub.admin.delivery.v1~.schema.json",
    "schemas/types/gts.vh.votehub.admin.webhook_endpoint.v1~.schema.json",
    "schemas/types/gts.vh.votehub.notifications.delivery.v1~.schema.json",
    "schemas/types/gts.vh.votehub.notifications.message.v1~.schema.json",
    "schemas/types/gts.vh.votehub.notifications.webhook.v1~.schema.json",
];

/// Admin resource types of this gear (docs/arch/product-administration.md §2), served by
/// its `AdminResourcesV1` provider; their schemas are in [`FILES`].
pub const ADMIN_TYPES: &[AdminType] = &[
    AdminType {
        type_id: gts_id!("vh.votehub.admin.webhook_endpoint.v1~"),
        display_name: "Webhook endpoints",
        fields: &["url", "event_types", "enabled", "last_delivery_status"],
        editable: &["enabled"],
    },
    AdminType {
        type_id: gts_id!("vh.votehub.admin.delivery.v1~"),
        display_name: "Webhook deliveries",
        fields: &[
            "webhook_id",
            "event_type",
            "status",
            "attempts",
            "response_status",
        ],
        editable: &[],
    },
];

/// GTS namespace of the gear: names its admin provider instance.
pub const NAMESPACE: &str = "notifications";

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
