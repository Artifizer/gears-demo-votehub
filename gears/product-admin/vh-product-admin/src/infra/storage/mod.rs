//! Storage of Product Admin (DESIGN §7.5): table `vh_product_admin_audit`, one row per
//! change by a product administrator. Rows carry the `owner_tenant_id` of the changed
//! resource and are read and written with the scope of the PDP through the secure ORM.

pub mod admin;
pub mod audit;
pub mod entity;
pub mod migrations;

pub use admin::AdminAudit;
pub use audit::SqlAuditStore;
