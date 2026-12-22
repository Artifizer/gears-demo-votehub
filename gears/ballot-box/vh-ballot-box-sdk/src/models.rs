//! Models of the Ballot Box contract (DESIGN §7.2).
//!
//! Field names are the JSON names; timestamps are RFC 3339 UTC. A choice's `value` is
//! shaped by the question's voting method (its `ballot_schema`).

use std::fmt;

use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use utoipa::ToSchema;
use uuid::Uuid;
use vh_elections_sdk::models::{ElectionKind, ElectionStatus, ResultsVisibility};

/// One question of a ballot form.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct FormQuestion {
    /// Question id.
    pub id: Uuid,
    /// Question text, plain.
    pub title: String,
    /// Longer text under it, in Markdown.
    #[serde(default)]
    pub description: String,
    /// Voting method plugin instance (`gts.cf.toolkit.plugins.plugin.v1~…`).
    pub method_type: String,
    /// The method's settings for this question (its `config_schema`).
    pub method_config: Value,
    /// JSON Schema of a valid choice for this question (from the method).
    pub ballot_schema: Value,
    /// Whether a ballot must answer it.
    pub required: bool,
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

/// The ballot of an election the caller may vote in, from its opening on.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct BallotForm {
    /// Election id.
    pub election_id: Uuid,
    /// Election title.
    pub title: String,
    /// Description of the election.
    #[serde(default)]
    pub description: String,
    /// Tenant that owns the election.
    pub owner_tenant_id: Uuid,
    /// Election, poll or survey.
    pub kind: ElectionKind,
    /// Lifecycle state; ballots are accepted only while `open`.
    pub status: ElectionStatus,
    /// Whether the ballot is secret.
    pub secret: bool,
    /// When voters see results.
    pub results_visibility: ResultsVisibility,
    /// Start of the voting window.
    pub opens_at: DateTime<Utc>,
    /// End of the voting window.
    pub closes_at: DateTime<Utc>,
    /// Whether the plan's voter limit is used up: no more ballots are accepted.
    pub voter_limit_reached: bool,
    /// The caller's participation, once they have voted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub participation: Option<Participation>,
    /// The caller's own choices, for open ballots only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub own_choices: Option<Vec<Choice>>,
    /// Questions in display order.
    pub questions: Vec<FormQuestion>,
}

/// The voter's choice for one question. Its `Debug` leaves the choice out, so that no
/// log line can show it (VH-NFR-SEC-007).
#[derive(Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct Choice {
    /// Question id.
    pub question_id: Uuid,
    /// The choice, validated by the question's method.
    pub value: Value,
}

impl fmt::Debug for Choice {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Choice")
            .field("question_id", &self.question_id)
            .finish_non_exhaustive()
    }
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
    /// When the ballot was accepted. For a secret ballot only this answer says it: the
    /// day is all that is stored.
    pub cast_at: DateTime<Utc>,
}

/// That the caller voted in an election; never what they chose.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct Participation {
    /// Election id.
    pub election_id: Uuid,
    /// The receipt given when the ballot was accepted.
    pub receipt: String,
    /// The day the ballot was accepted (UTC).
    pub cast_on: NaiveDate,
    /// When exactly, for open ballots only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cast_at: Option<DateTime<Utc>>,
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
    /// Ballots stored; always equals `participations`: both are written together.
    pub sealed_ballots: u64,
}

/// A stored ballot: without its voter (secret ballots) or with it (open ballots).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct SealedBallot {
    /// Ballot id, random: the order of the ids says nothing about the order of voting.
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
