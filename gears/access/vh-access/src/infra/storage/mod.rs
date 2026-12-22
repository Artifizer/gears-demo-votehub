//! Storage of the Access gear: table `vh_access_role_assignments`.

pub mod entity;
pub mod migrations;
pub mod repo;

pub use repo::SqlAssignmentStore;
