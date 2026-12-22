//! Models of the Election Manager contract (DESIGN §7.1).
//!
//! Field names are the JSON names; timestamps are RFC 3339 UTC.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use utoipa::ToSchema;
use uuid::Uuid;

/// Lifecycle state of an election (DESIGN §7.1 state machine).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ElectionStatus {
    /// Being edited; not visible to voters.
    Draft,
    /// Validated, licence checked, waiting for `opens_at`.
    Scheduled,
    /// Accepting ballots; the eligibility snapshot is frozen.
    Open,
    /// No more ballots; results are being reconciled.
    Closed,
    /// Results released to voters.
    Released,
}

/// What the consultation is for. It chooses the wording and the builder's defaults only:
/// every rule follows the explicit settings (ADR-0019).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ElectionKind {
    /// A formal decision.
    #[default]
    Election,
    /// A quick question.
    Poll,
    /// Feedback on several closed questions.
    Survey,
}

/// Whether choices can be linked to voters.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Secrecy {
    /// Open ballot: each choice is stored with its voter.
    Open,
    /// Secret ballot: participation and choices are stored apart (ADR-0006).
    Secret,
}

/// When voters see the tallies.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ResultsVisibility {
    /// Only after a manager releases the reconciled results.
    AfterRelease,
    /// Live while the election is open (open ballots only).
    Live,
}

/// Kind of quorum rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum QuorumKind {
    /// No quorum.
    None,
    /// At least `value` percent of the eligible voters.
    Percent,
    /// At least `value` voters.
    Count,
}

/// Quorum rule of an election.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct Quorum {
    /// Kind of rule.
    pub kind: QuorumKind,
    /// Percent (1–100) or voter count; absent for `none`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<u32>,
}

/// A group whose members are eligible (DESIGN §6.6).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct EligibleGroup {
    /// Resource Group id of the user group.
    pub group_id: Uuid,
    /// Whether members of nested groups are eligible too.
    #[serde(default)]
    pub include_subgroups: bool,
}

/// An option of a question, as written by the manager.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct NewOption {
    /// Text shown to voters.
    pub label: String,
}

/// An option of a question.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct ElectionOption {
    /// Option id.
    pub id: Uuid,
    /// Order within the question, from 0.
    pub position: u32,
    /// Text shown to voters.
    pub label: String,
}

/// A question, as written by the manager.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct NewQuestion {
    /// Question text, plain.
    pub title: String,
    /// Longer text under it, in Markdown (VH-QST-015); clients show no raw HTML from it.
    #[serde(default)]
    pub description: String,
    /// GTS instance id of the voting method plugin, for example
    /// `gts.cf.toolkit.plugins.plugin.v1~vh.votehub.methods.voting_method.v1~vh.votehub.methods.single_choice.v1`.
    pub method_type: String,
    /// Method configuration, validated against the method's `config_schema`.
    #[serde(default)]
    pub method_config: Value,
    /// Whether a ballot must answer it (VH-QST-010).
    #[serde(default = "required")]
    pub required: bool,
    /// Options, in display order.
    pub options: Vec<NewOption>,
}

/// Questions are required unless they say otherwise.
const fn required() -> bool {
    true
}

/// A question of an election.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct Question {
    /// Question id.
    pub id: Uuid,
    /// Order within the election, from 0.
    pub position: u32,
    /// Question text, plain.
    pub title: String,
    /// Longer text under it, in Markdown.
    #[serde(default)]
    pub description: String,
    /// GTS instance id of the voting method plugin.
    pub method_type: String,
    /// Method configuration.
    pub method_config: Value,
    /// Whether a ballot must answer it.
    #[serde(default = "required")]
    pub required: bool,
    /// Options, in display order.
    pub options: Vec<ElectionOption>,
}

/// An election (DESIGN §7.1 `elections` with its questions and groups).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct Election {
    /// Election id.
    pub id: Uuid,
    /// Tenant that owns the election.
    pub owner_tenant_id: Uuid,
    /// Election collection (Resource Group) the election belongs to; absent only for one
    /// made before collections.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub collection_group_id: Option<Uuid>,
    /// Title.
    pub title: String,
    /// Description shown to voters.
    #[serde(default)]
    pub description: String,
    /// Election, poll or survey.
    pub kind: ElectionKind,
    /// Lifecycle state.
    pub status: ElectionStatus,
    /// Open or secret ballot.
    pub secrecy: Secrecy,
    /// Start of the voting window.
    pub opens_at: DateTime<Utc>,
    /// End of the voting window.
    pub closes_at: DateTime<Utc>,
    /// Quorum rule.
    pub quorum: Quorum,
    /// When voters see the tallies.
    pub results_visibility: ResultsVisibility,
    /// Voter limit taken from the plan at scheduling (raised on upgrade).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub voter_limit: Option<u32>,
    /// Groups whose members are eligible.
    pub eligible_groups: Vec<EligibleGroup>,
    /// Questions, in display order.
    pub questions: Vec<Question>,
    /// Number of eligible voters, once the snapshot is frozen.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub eligible_count: Option<u64>,
    /// Creation time.
    pub created_at: DateTime<Utc>,
    /// Last change.
    pub updated_at: DateTime<Utc>,
    /// When the results were released.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub released_at: Option<DateTime<Utc>>,
    /// Who released the results.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub released_by: Option<Uuid>,
}

/// A new draft election.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct NewElection {
    /// Tenant that owns the election: the organization or one of its faculties; the
    /// caller's tenant when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner_tenant_id: Option<Uuid>,
    /// Election collection to put the election in, for good: one of the owner tenant or of
    /// a tenant above it. Default: *General* of the organization.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub collection_group_id: Option<Uuid>,
    /// Title.
    pub title: String,
    /// Description shown to voters.
    #[serde(default)]
    pub description: String,
    /// Election, poll or survey.
    #[serde(default)]
    pub kind: ElectionKind,
    /// Open or secret ballot (secret needs a plan that licenses it).
    pub secrecy: Secrecy,
    /// Start of the voting window.
    pub opens_at: DateTime<Utc>,
    /// End of the voting window.
    pub closes_at: DateTime<Utc>,
    /// Quorum rule.
    pub quorum: Quorum,
    /// When voters see the tallies.
    pub results_visibility: ResultsVisibility,
    /// Groups whose members are eligible ("Send to groups").
    #[serde(default)]
    pub eligible_groups: Vec<EligibleGroup>,
    /// Questions, in display order.
    #[serde(default)]
    pub questions: Vec<NewQuestion>,
}

/// Changes to an election; absent fields stay as they are. A scheduled or open election
/// accepts a new title, description and end time only.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct ElectionPatch {
    /// New title.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// New description.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// New kind.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<ElectionKind>,
    /// New ballot secrecy.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub secrecy: Option<Secrecy>,
    /// New start of the voting window.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opens_at: Option<DateTime<Utc>>,
    /// New end of the voting window.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub closes_at: Option<DateTime<Utc>>,
    /// New quorum rule.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quorum: Option<Quorum>,
    /// New results visibility.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub results_visibility: Option<ResultsVisibility>,
    /// Replaces the eligible groups.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub eligible_groups: Option<Vec<EligibleGroup>>,
    /// Replaces the questions.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub questions: Option<Vec<NewQuestion>>,
}

/// An election in a list (no questions).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct ElectionSummary {
    /// Election id.
    pub id: Uuid,
    /// Tenant that owns the election.
    pub owner_tenant_id: Uuid,
    /// Election collection, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub collection_group_id: Option<Uuid>,
    /// Title.
    pub title: String,
    /// Election, poll or survey.
    pub kind: ElectionKind,
    /// Lifecycle state.
    pub status: ElectionStatus,
    /// Open or secret ballot.
    pub secrecy: Secrecy,
    /// Start of the voting window.
    pub opens_at: DateTime<Utc>,
    /// End of the voting window.
    pub closes_at: DateTime<Utc>,
    /// Quorum rule.
    pub quorum: Quorum,
    /// When voters see the tallies.
    pub results_visibility: ResultsVisibility,
    /// Number of eligible voters, once the snapshot is frozen.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub eligible_count: Option<u64>,
}

/// One page of elections.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct ElectionPage {
    /// Elections of this page.
    pub items: Vec<ElectionSummary>,
    /// Cursor of the next page; absent on the last page.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_cursor: Option<String>,
}

/// List query (`OData` `$filter` / `$orderby`, cursor paging).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, toolkit::QueryParams)]
pub struct ListQuery {
    /// `OData` filter, for example `status eq 'open'`.
    #[serde(rename = "$filter", default, skip_serializing_if = "Option::is_none")]
    pub filter: Option<String>,
    /// `OData` order, for example `opens_at desc`.
    #[serde(rename = "$orderby", default, skip_serializing_if = "Option::is_none")]
    pub orderby: Option<String>,
    /// Page size.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<u64>,
    /// `next_cursor` of the previous page.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cursor: Option<String>,
}

/// Eligibility of an election: the count for staff, the members for managers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct Eligibility {
    /// Election id.
    pub election_id: Uuid,
    /// Whether the snapshot is frozen (the election has opened).
    pub frozen: bool,
    /// Eligible voters: the snapshot size once frozen, else the current group members.
    pub eligible_count: u64,
    /// Eligible voters of this page, when `members=true` was asked.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub voters: Vec<Uuid>,
    /// Cursor of the next page of voters.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_cursor: Option<String>,
}

/// Query of the eligibility endpoint.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, toolkit::QueryParams)]
pub struct EligibilityQuery {
    /// List the voters too (managers and admins only).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub members: Option<bool>,
    /// Page size of the voter list.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<u64>,
    /// `next_cursor` of the previous page.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cursor: Option<String>,
}

/// An election as its voter sees it in the user panel.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct VoterElection {
    /// Election id.
    pub id: Uuid,
    /// Title.
    pub title: String,
    /// Description.
    #[serde(default)]
    pub description: String,
    /// Election, poll or survey.
    pub kind: ElectionKind,
    /// Lifecycle state (`open`, `closed` or `released` for voters).
    pub status: ElectionStatus,
    /// Open or secret ballot.
    pub secrecy: Secrecy,
    /// Start of the voting window.
    pub opens_at: DateTime<Utc>,
    /// End of the voting window.
    pub closes_at: DateTime<Utc>,
}

/// One page of the caller's eligible elections.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct VoterElectionPage {
    /// Elections of this page.
    pub items: Vec<VoterElection>,
    /// Cursor of the next page.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_cursor: Option<String>,
}

/// What Ballot Box needs to accept a ballot: the frozen definition of an open election.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct VotingView {
    /// Election id.
    pub election_id: Uuid,
    /// Tenant that owns the election.
    pub owner_tenant_id: Uuid,
    /// Title.
    pub title: String,
    /// Description.
    #[serde(default)]
    pub description: String,
    /// Election, poll or survey.
    pub kind: ElectionKind,
    /// Lifecycle state.
    pub status: ElectionStatus,
    /// Open or secret ballot.
    pub secrecy: Secrecy,
    /// When voters see results.
    pub results_visibility: ResultsVisibility,
    /// Start of the voting window.
    pub opens_at: DateTime<Utc>,
    /// End of the voting window.
    pub closes_at: DateTime<Utc>,
    /// Voter limit of the election's plan.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub voter_limit: Option<u32>,
    /// Questions with their methods and options.
    pub questions: Vec<Question>,
}

/// Whether a user is in an election's eligibility snapshot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct SnapshotMembership {
    /// Election id.
    pub election_id: Uuid,
    /// User id.
    pub user_id: Uuid,
    /// Whether the user is in the snapshot.
    pub eligible: bool,
}

// `OperationBuilder` accepts only DTOs marked as API DTOs; the derives above do the
// work, these are tag traits.
mod api_dto_markers {
    use toolkit::api::api_dto::{RequestApiDto, ResponseApiDto};

    use super::{
        Election, ElectionPage, ElectionPatch, Eligibility, EligibilityQuery, ListQuery,
        NewElection, SnapshotMembership, VoterElectionPage, VotingView,
    };

    impl RequestApiDto for NewElection {}
    impl RequestApiDto for ElectionPatch {}
    impl RequestApiDto for ListQuery {}
    impl RequestApiDto for EligibilityQuery {}
    impl ResponseApiDto for Election {}
    impl ResponseApiDto for ElectionPage {}
    impl ResponseApiDto for Eligibility {}
    impl ResponseApiDto for VoterElectionPage {}
    impl ResponseApiDto for VotingView {}
    impl ResponseApiDto for SnapshotMembership {}
}
