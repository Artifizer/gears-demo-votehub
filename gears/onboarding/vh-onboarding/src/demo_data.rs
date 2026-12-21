//! The demo data file (`onboarding.demo_data`, `config/demo-data.json`).

use serde::Deserialize;
use uuid::Uuid;
use vh_access_sdk::models::Role;
use vh_licensing_sdk::models::PlanId;

/// The demo data file.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DemoData {
    /// Password of every demo user.
    pub password: String,
    /// Organizations.
    pub organizations: Vec<DemoOrganization>,
}

/// One organization with everything in it.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DemoOrganization {
    /// Tenant id.
    pub id: Uuid,
    /// Name.
    pub name: String,
    /// Plan.
    pub plan: PlanId,
    /// Faculties.
    pub departments: Vec<DemoDepartment>,
    /// Groups, parents first.
    pub groups: Vec<DemoGroup>,
    /// Users.
    pub users: Vec<DemoUser>,
}

/// A faculty.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DemoDepartment {
    /// Tenant id.
    pub id: Uuid,
    /// Name.
    pub name: String,
}

/// A user group of the organization's tenant.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DemoGroup {
    /// Group id.
    pub id: Uuid,
    /// Name.
    pub name: String,
    /// Parent group.
    #[serde(default)]
    pub parent_id: Option<Uuid>,
    /// Roles every member gets.
    #[serde(default)]
    pub roles: Vec<DemoRole>,
}

/// A role at a tenant.
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DemoRole {
    /// Role.
    pub role: Role,
    /// Tenant.
    pub tenant_id: Uuid,
}

/// A user.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DemoUser {
    /// Username.
    pub username: String,
    /// Email.
    pub email: String,
    /// Given name.
    pub first_name: String,
    /// Family name.
    pub last_name: String,
    /// Tenant the user belongs to.
    pub tenant_id: Uuid,
    /// Roles.
    #[serde(default)]
    pub roles: Vec<DemoRole>,
    /// Groups the user is a member of.
    #[serde(default)]
    pub groups: Vec<Uuid>,
}
