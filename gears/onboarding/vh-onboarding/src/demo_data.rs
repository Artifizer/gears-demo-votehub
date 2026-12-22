//! The demo data file (`onboarding.demo_data`): `config/demo-data.json`, or
//! `config/demo-world.json` with a population around the demo users.

use serde::Deserialize;
use uuid::Uuid;
use vh_access_sdk::models::Role;
use vh_elections_sdk::models::{ElectionKind, NewQuestion, ResultsVisibility, Secrecy};
use vh_licensing_sdk::models::PlanId;

/// The demo data file.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DemoData {
    /// Password of the demo users who can sign in.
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
    /// Username of the election manager who closes and releases the elections: the
    /// service identity may not.
    #[serde(default)]
    pub manager: Option<String>,
    /// Election collections of the organization's tenant.
    #[serde(default)]
    pub collections: Vec<DemoCollection>,
    /// Elections, made once their voters exist.
    #[serde(default)]
    pub elections: Vec<DemoElection>,
}

/// An election collection.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DemoCollection {
    /// Group id.
    pub id: Uuid,
    /// Name.
    pub name: String,
}

/// An election; its times count from the moment it is made.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DemoElection {
    /// Tenant that owns it: the organization or a faculty.
    pub tenant_id: Uuid,
    /// Collection.
    pub collection_id: Uuid,
    /// Title: an election of the tenant with this title is not made again.
    pub title: String,
    /// Description.
    pub description: String,
    /// How far it is taken.
    pub stage: DemoStage,
    /// Election, poll or survey.
    #[serde(default)]
    pub kind: ElectionKind,
    /// Open or secret ballot.
    pub secrecy: Secrecy,
    /// When voters see the tallies.
    pub results_visibility: ResultsVisibility,
    /// Hours until voting starts; an open election starts at once.
    #[serde(default = "one")]
    pub opens_in_hours: u32,
    /// Hours until voting ends.
    pub closes_in_hours: u32,
    /// Share of the eligible voters that makes the result count.
    #[serde(default)]
    pub quorum_percent: Option<u32>,
    /// Groups it is sent to, with their subgroups.
    pub groups: Vec<Uuid>,
    /// Questions.
    pub questions: Vec<NewQuestion>,
    /// Ballots cast once it is open, in this order.
    #[serde(default)]
    pub ballots: Vec<DemoBallot>,
}

/// The ballot of a user of the same organization. Its `Debug` leaves the answers out, as
/// for every ballot.
#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DemoBallot {
    /// Username.
    pub voter: String,
    /// For each question the positions of the chosen options, or for a rating the score of
    /// every option; empty when an optional question is left out.
    pub answers: Vec<Vec<u32>>,
}

impl std::fmt::Debug for DemoBallot {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DemoBallot")
            .field("voter", &self.voter)
            .finish_non_exhaustive()
    }
}

const fn one() -> u32 {
    1
}

const fn yes() -> bool {
    true
}

/// How far a demo election is taken.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DemoStage {
    /// Left as a draft.
    Draft,
    /// Waits for its start.
    Scheduled,
    /// Ballots are accepted.
    Open,
    /// The voting has ended, the results wait for their release.
    Closed,
    /// Voters see the results.
    Released,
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
    /// Whether the user gets the password of the file; without one nobody can sign in as
    /// them.
    #[serde(default = "yes")]
    pub sign_in: bool,
    /// Roles.
    #[serde(default)]
    pub roles: Vec<DemoRole>,
    /// Groups the user is a member of.
    #[serde(default)]
    pub groups: Vec<Uuid>,
}
