//! Resource errors of the Licensing contract (RFC 9457 problem details).

use toolkit_canonical_errors::resource_error;

/// Errors about the plan catalog (`gts.vh.votehub.licensing.catalog.v1~`).
#[resource_error(gts_id!("vh.votehub.licensing.catalog.v1~"))]
pub struct CatalogResourceError;

/// Errors about an account's licence (`gts.vh.votehub.licensing.license.v1~`).
#[resource_error(gts_id!("vh.votehub.licensing.license.v1~"))]
pub struct LicenseResourceError;
