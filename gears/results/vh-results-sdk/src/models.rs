//! Models of the Results Engine contract (DESIGN §7.3).
//!
//! Field names are the JSON names; timestamps are RFC 3339 UTC. A question's outcome is
//! shaped by its voting method (its `result_schema`).

use chrono::{DateTime, NaiveDate, Utc};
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

/// Query of a paged list.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, toolkit::QueryParams)]
pub struct PageQuery {
    /// Page size.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<u64>,
    /// `next_cursor` of the previous page.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cursor: Option<String>,
}

/// One page of turnout figures.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct TurnoutPage {
    /// One per election that has opened.
    pub items: Vec<Turnout>,
    /// Cursor of the next page; absent on the last page.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_cursor: Option<String>,
}

/// Ballots accepted within one hour.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct TurnoutHour {
    /// Start of the hour.
    pub hour: DateTime<Utc>,
    /// Ballots accepted in it.
    pub accepted: u64,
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
    /// Turnout over time, oldest hour first; hours without a ballot are left out.
    pub history: Vec<TurnoutHour>,
    /// Tallies so far; none for a secret ballot until its results are reconciled.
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

/// Outcome of comparing the counted ballots with the accepted ones (VH-RES-012).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ReconciliationStatus {
    /// Voting has ended and the ballots are being counted.
    Pending,
    /// Every participation has a ballot and every ballot is counted.
    Matched,
    /// The totals differ; they are compared again until they match.
    Mismatched,
}

/// The totals compared after closing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct Reconciliation {
    /// Outcome.
    pub status: ReconciliationStatus,
    /// Voters who voted, at Ballot Box.
    pub participations: u64,
    /// Ballots stored at Ballot Box.
    pub ballots: u64,
    /// Ballots counted.
    pub counted: u64,
    /// When the totals were compared.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reconciled_at: Option<DateTime<Utc>>,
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
    /// One tally per question; empty while a secret ballot is not reconciled and when
    /// `suppressed`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub questions: Vec<QuestionTally>,
    /// Whether the tallies are held back because too few secret ballots were cast to
    /// keep them secret (VH-ANO-013).
    pub suppressed: bool,
    /// The compared totals, for staff once voting has ended.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reconciliation: Option<Reconciliation>,
    /// When the results were released.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub released_at: Option<DateTime<Utc>>,
}

/// Dashboard figures across the caller's elections.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct Overview {
    /// Elections open now.
    pub open_elections: u64,
    /// Elections scheduled.
    pub scheduled_elections: u64,
    /// Elections closed and not yet released.
    pub awaiting_release: u64,
    /// Ballots cast in open elections.
    pub ballots_cast: u64,
    /// Ballots cast per day in all elections: the last 30 days, today included.
    pub ballots_per_day: Vec<BallotDay>,
}

/// The ballots of one day.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct BallotDay {
    /// The day (UTC).
    pub day: NaiveDate,
    /// Ballots cast on it.
    pub ballots: u64,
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

    use super::{ElectionResults, Export, LiveState, NewExport, Overview, Turnout, TurnoutPage};

    impl RequestApiDto for NewExport {}
    impl ResponseApiDto for LiveState {}
    impl ResponseApiDto for Turnout {}
    impl ResponseApiDto for TurnoutPage {}
    impl ResponseApiDto for ElectionResults {}
    impl ResponseApiDto for Overview {}
    impl ResponseApiDto for Export {}
}
