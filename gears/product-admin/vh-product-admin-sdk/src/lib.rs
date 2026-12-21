//! Product Admin contracts (DESIGN §6.4, §12; docs/arch/product-administration.md).
//!
//! * [`AdminResourcesV1`]: the provider contract every VoteHub gear implements for its
//!   admin resource types (`gts.vh.votehub.admin.*`). A gear registers its provider in
//!   the `ClientHub` under the scope of its provider plugin instance
//!   ([`gts::provider_instance`]); Product Admin lists the instances from Types Registry
//!   and resolves each provider.
//! * [`ProductAdminApi`]: the panel's API, projected onto `/cf/product-admin/v1` by
//!   [`ProductAdminApiRest`].
//!
//! No admin resource has a field for ballot choices, participation lists, eligibility
//! members or secrets (product-administration.md §3.5).

pub mod contract;
pub mod error;
pub mod gts;
pub mod models;
pub mod provider;
pub mod rest;

/// The plugin type of admin resource providers, published by Product Admin.
pub const PROVIDER_TYPE_FILE: (&str, &str) = (
    "schemas/types/gts.cf.toolkit.plugins.plugin.v1~vh.votehub.admin.resource_provider.v1~.schema.json",
    include_str!(
        "../schemas/types/gts.cf.toolkit.plugins.plugin.v1~vh.votehub.admin.resource_provider.v1~.schema.json"
    ),
);

pub use contract::{ProductAdminApi, product_admin_api_ir};
pub use error::{AdminResourceError, AuditRecordResourceError};
pub use provider::AdminResourcesV1;
pub use rest::{ProductAdminApiRest, product_admin_api_rest_http_binding};

#[cfg(feature = "rest-client")]
pub use rest::{ProductAdminApiRestClient, ProductAdminApiRestResolvingClient};
