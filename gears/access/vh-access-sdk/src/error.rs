//! Resource errors of the Access contract (RFC 9457 problem details).

use toolkit_canonical_errors::resource_error;

/// Errors about a role assignment (`gts.vh.votehub.access.role_assignment.v1~`).
#[resource_error(gts_id!("vh.votehub.access.role_assignment.v1~"))]
pub struct RoleAssignmentResourceError;
