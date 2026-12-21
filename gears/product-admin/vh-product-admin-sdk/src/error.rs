//! Resource errors of the Product Admin contracts (RFC 9457 problem details).

use toolkit_canonical_errors::resource_error;

/// Errors about the admin resource registry and the resources it lists
/// (`gts.vh.votehub.admin.registry.v1~`).
#[resource_error(gts_id!("vh.votehub.admin.registry.v1~"))]
pub struct AdminResourceError;

/// Errors about the product-admin audit (`gts.vh.votehub.admin.audit_record.v1~`).
#[resource_error(gts_id!("vh.votehub.admin.audit_record.v1~"))]
pub struct AuditRecordResourceError;
