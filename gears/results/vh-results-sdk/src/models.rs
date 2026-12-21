//! Models of the Results Engine contract (DESIGN §7.3).
//!
//! Field names are the JSON names; timestamps are RFC 3339 UTC. A question's outcome is
//! shaped by its voting method (its `result_schema`).

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use utoipa::ToSchema;
use uuid::Uuid;

/// Turnout of an election.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct Turnout {
    /// Election id.
    pub election_id: Uuid,
    /// Eligible voters (the snapshot size).
    pub eligible: u64,
    /// Voters who cast a ballot.
    pub participated: u64,
    /// `participated / eligible`, in percent.
    pub percent: f64,
    /// When the figures last changed.
    pub updated_at: DateTime<Utc>,
}

/// Tally of one question as its method reports it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct QuestionTally {
    /// Question id.
    pub question_id: Uuid,
    /// Voting method plugin instance.
    pub method_type: String,
    /// The method's result, valid against its `result_schema`.
    pub outcome: Value,
}

/// Live figures and the event sequence they reflect: the starting point for live
/// updates from `results.live`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct LiveState {
    /// Election id.
    pub election_id: Uuid,
    /// Sequence of the last applied event; newer events have a higher `seq`.
    pub seq: u64,
    /// Turnout.
    pub turnout: Turnout,
    /// Tallies the caller may see (open ballots, or `live` visibility).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tallies: Vec<QuestionTally>,
}

/// How final an election's results are.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ResultsStage {
    /// Counted from events while open or just closed.
    Provisional,
    /// Reconciled with Ballot Box after closing.
    Reconciled,
    /// Released to voters.
    Released,
}

/// Results of an election.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct ElectionResults {
    /// Election id.
    pub election_id: Uuid,
    /// How final the results are.
    pub stage: ResultsStage,
    /// Whether the quorum was met.
    pub quorum_met: bool,
    /// Turnout.
    pub turnout: Turnout,
    /// One tally per question.
    pub questions: Vec<QuestionTally>,
}

/// Dashboard figures across the caller's elections.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct Overview {
    /// Elections open now.
    pub open_elections: u64,
    /// Elections scheduled.
    pub scheduled_elections: u64,
    /// Elections closed and not yet released.
    pub awaiting_release: u64,
    /// Ballots cast in open elections.
    pub ballots_cast: u64,
}

/// Format of a results export.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ExportFormat {
    /// Comma-separated values.
    Csv,
    /// JSON document.
    Json,
    /// Printable report.
    Pdf,
}

/// An export to start.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct NewExport {
    /// Format.
    pub format: ExportFormat,
}

/// State of an export.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ExportStatus {
    /// Queued or running.
    Pending,
    /// Ready to download.
    Ready,
    /// Failed.
    Failed,
}

/// A results export.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct Export {
    /// Export id.
    pub id: Uuid,
    /// Election id.
    pub election_id: Uuid,
    /// Format.
    pub format: ExportFormat,
    /// State.
    pub status: ExportStatus,
    /// Download location once ready.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub download_url: Option<String>,
    /// When it was requested.
    pub created_at: DateTime<Utc>,
}

// `OperationBuilder` accepts only DTOs marked as API DTOs; the derives above do the
// work, these are tag traits.
mod api_dto_markers {
    use toolkit::api::api_dto::{RequestApiDto, ResponseApiDto};

    use super::{ElectionResults, Export, LiveState, NewExport, Overview, Turnout};

    impl RequestApiDto for NewExport {}
    impl ResponseApiDto for LiveState {}
    impl ResponseApiDto for Turnout {}
    impl ResponseApiDto for ElectionResults {}
    impl ResponseApiDto for Overview {}
    impl ResponseApiDto for Export {}
}
