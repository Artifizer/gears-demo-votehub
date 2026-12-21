//! GTS identifiers of Product Admin (docs/arch/product-administration.md) and the PEP
//! actions of admin resource types.

use toolkit_gts::gts_id;

/// Whether `type_id` names a VoteHub admin resource type (`gts.vh.votehub.admin.*`);
/// Product Admin serves no other type.
#[must_use]
pub fn is_admin_type(type_id: &str) -> bool {
    type_id
        .strip_prefix(::gts::GTS_ID_PREFIX)
        .is_some_and(|rest| rest.starts_with("vh.votehub.admin."))
}

/// Resource type of the registry (union of every provider's `describe`).
pub const REGISTRY_TYPE: &str = gts_id!("vh.votehub.admin.registry.v1~");
/// Resource type of the platform overview.
pub const OVERVIEW_TYPE: &str = gts_id!("vh.votehub.admin.overview.v1~");
/// Admin resource type of the product-admin audit.
pub const AUDIT_RECORD_TYPE: &str = gts_id!("vh.votehub.admin.audit_record.v1~");
/// Resource type of the tenant audit and event history.
pub const TENANT_AUDIT_TYPE: &str = gts_id!("vh.votehub.audit.record.v1~");

/// Plugin type of admin resource providers ([`crate::AdminResourcesV1`]).
pub const PROVIDER_TYPE: &str =
    gts_id!("cf.toolkit.plugins.plugin.v1~vh.votehub.admin.resource_provider.v1~");

/// The provider instance of the gear whose GTS namespace is `namespace`, for example
/// `elections`: the `ClientHub` scope its [`crate::AdminResourcesV1`] is registered
/// under.
#[must_use]
pub fn provider_instance(namespace: &str) -> String {
    format!("{PROVIDER_TYPE}vh.votehub.{namespace}.admin_provider.v1")
}

/// PEP actions on admin resource types.
pub mod actions {
    /// Describe the registry.
    pub const DESCRIBE: &str = "describe";
    /// List or search.
    pub const LIST: &str = "list";
    /// Read one item.
    pub const GET: &str = "get";
    /// Change editable fields (`product_admin` only).
    pub const UPDATE: &str = "update";
}
