//! GTS identifiers of the Access gear and the PEP actions of its resource type.

use toolkit_gts::gts_id;

/// Resource type of a role assignment.
pub const ROLE_ASSIGNMENT_TYPE: &str = gts_id!("vh.votehub.access.role_assignment.v1~");

/// PEP actions of [`ROLE_ASSIGNMENT_TYPE`].
pub mod actions {
    /// List the assignments of a tenant subtree.
    pub const LIST: &str = "list";
    /// Assign a role.
    pub const CREATE: &str = "create";
    /// Withdraw an assignment.
    pub const DELETE: &str = "delete";
}
