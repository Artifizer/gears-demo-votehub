//! Models of the Ballot Box contract (DESIGN §7.2).
//!
//! Field names are the JSON names; timestamps are RFC 3339 UTC. A choice's `value` is
//! shaped by the question's voting method (its `ballot_schema`).

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use utoipa::ToSchema;
use uuid::Uuid;

/// One question of a ballot form.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct FormQuestion {
    /// Question id.
    pub id: Uuid,
    /// Question text.
    pub title: String,
    /// Voting method plugin instance (`gts.cf.toolkit.plugins.plugin.v1~…`).
    pub method_type: String,
    /// JSON Schema of a valid choice for this question (from the method).
    pub ballot_schema: Value,
    /// Options in display order.
    pub options: Vec<FormOption>,
}

/// One option of a ballot form question.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct FormOption {
    /// Option id.
    pub id: Uuid,
    /// Label shown to the voter.
    pub label: String,
}

/// What a voter fills in for an open election.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct BallotForm {
    /// Election id.
    pub election_id: Uuid,
    /// Election title.
    pub title: String,
    /// Whether the ballot is secret.
    pub secret: bool,
    /// End of the voting window.
    pub closes_at: DateTime<Utc>,
    /// Whether the caller has already voted.
    pub already_voted: bool,
    /// Questions in display order.
    pub questions: Vec<FormQuestion>,
}

/// The voter's choice for one question.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct Choice {
    /// Question id.
    pub question_id: Uuid,
    /// The choice, validated by the question's method.
    pub value: Value,
}

/// A ballot to cast.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct NewBallot {
    /// One choice per question.
    pub choices: Vec<Choice>,
}

/// Proof that a ballot was accepted; carries no choice.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct BallotReceipt {
    /// Election id.
    pub election_id: Uuid,
    /// Receipt code the voter can keep.
    pub receipt: String,
    /// When the ballot was accepted.
    pub cast_at: DateTime<Utc>,
}

/// That the caller voted in an election; never what they chose.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct Participation {
    /// Election id.
    pub election_id: Uuid,
    /// When the ballot was accepted.
    pub cast_at: DateTime<Utc>,
}

/// One page of the caller's participations.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct ParticipationPage {
    /// Participations of this page.
    pub items: Vec<Participation>,
    /// Cursor of the next page.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_cursor: Option<String>,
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

/// Ballot counts of an election, for turnout and reconciliation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct BallotCounts {
    /// Election id.
    pub election_id: Uuid,
    /// Voters who cast a ballot.
    pub participations: u64,
    /// Sealed ballots stored; equals `participations` once reconciled.
    pub sealed_ballots: u64,
}

/// A stored ballot without its voter (secret ballots) or with it (open ballots).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct SealedBallot {
    /// Sealed ballot id.
    pub id: Uuid,
    /// Voter id, for open ballots only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub voter_id: Option<Uuid>,
    /// One choice per question.
    pub choices: Vec<Choice>,
}

/// One page of sealed ballots.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct SealedBallotPage {
    /// Sealed ballots of this page.
    pub items: Vec<SealedBallot>,
    /// Cursor of the next page.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_cursor: Option<String>,
}

// `OperationBuilder` accepts only DTOs marked as API DTOs; the derives above do the
// work, these are tag traits.
mod api_dto_markers {
    use toolkit::api::api_dto::{RequestApiDto, ResponseApiDto};

    use super::{
        BallotCounts, BallotForm, BallotReceipt, NewBallot, PageQuery, ParticipationPage,
        SealedBallotPage,
    };

    impl RequestApiDto for NewBallot {}
    impl RequestApiDto for PageQuery {}
    impl ResponseApiDto for BallotForm {}
    impl ResponseApiDto for BallotReceipt {}
    impl ResponseApiDto for ParticipationPage {}
    impl ResponseApiDto for BallotCounts {}
    impl ResponseApiDto for SealedBallotPage {}
}
