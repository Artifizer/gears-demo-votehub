//! Rules of a ballot: when it is accepted, that it answers every required question, each
//! once, and the voter's receipt.

use std::collections::BTreeSet;

use chrono::{DateTime, Utc};
use toolkit_canonical_errors::CanonicalError;
use toolkit_macros::domain_model;
use uuid::Uuid;
use vh_ballot_box_sdk::models::Choice;
use vh_elections_sdk::models::{ElectionStatus, Question, VotingView};

use super::ports::Methods;

/// One thing wrong with a ballot.
#[domain_model]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Violation {
    /// JSON path of the field.
    pub field: String,
    /// The rule, never the choice.
    pub description: String,
    /// Machine-readable reason.
    pub reason: &'static str,
}

/// Whether ballots are accepted at `now` (VH-VOT-002). The clock closes an election up to
/// a scheduler round late, so the end of the window counts too.
#[must_use]
pub fn is_open(election: &VotingView, now: DateTime<Utc>) -> bool {
    election.status == ElectionStatus::Open && now < election.closes_at
}

/// Checks that `choices` answers every required question, none twice, each as its method
/// allows (VH-VOT-003, VH-QST-010).
///
/// # Errors
/// `Internal` when the plugin of a question's method is not installed.
pub fn check(
    questions: &[Question],
    choices: &[Choice],
    methods: &dyn Methods,
) -> Result<Vec<Violation>, CanonicalError> {
    let mut found = Vec::new();
    let mut answered = BTreeSet::new();
    for (n, choice) in choices.iter().enumerate() {
        let Some(question) = questions.iter().find(|q| q.id == choice.question_id) else {
            found.push(Violation {
                field: format!("choices[{n}].question_id"),
                description: "not a question of this election".to_owned(),
                reason: "UNKNOWN_QUESTION",
            });
            continue;
        };
        if !answered.insert(question.id) {
            found.push(Violation {
                field: format!("choices[{n}].question_id"),
                description: "the question is answered twice".to_owned(),
                reason: "DUPLICATE_ANSWER",
            });
            continue;
        }
        let options: Vec<Uuid> = question.options.iter().map(|option| option.id).collect();
        let checked = methods.check(
            &question.method_type,
            &question.method_config,
            &options,
            &choice.value,
        );
        match checked {
            None => return Err(no_method(&question.method_type)),
            Some(Ok(())) => {}
            Some(Err(rule)) => found.push(Violation {
                field: format!("choices[{n}].value"),
                description: rule,
                reason: "INVALID_CHOICE",
            }),
        }
    }
    let missing = questions
        .iter()
        .filter(|q| q.required && !answered.contains(&q.id));
    found.extend(missing.map(|question| Violation {
        field: "choices".to_owned(),
        description: format!("question {} is not answered", question.id),
        reason: "MISSING_ANSWER",
    }));
    Ok(found)
}

/// An election uses a method whose plugin this server does not run.
#[must_use]
pub fn no_method(method_type: &str) -> CanonicalError {
    CanonicalError::internal(format!("no voting method {method_type} is installed")).create()
}

/// The receipt of a participation (VH-VOT-005): 60 bits of its random id, in an alphabet
/// without look-alikes.
#[must_use]
pub fn receipt(participation_id: Uuid) -> String {
    const ALPHABET: &[u8; 32] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
    let bytes = participation_id.into_bytes();
    // Bytes 6 and 8 hold the version and the variant, which are the same in every id.
    let random = [0, 1, 2, 3, 4, 5, 7, 9].map(|n: usize| bytes[n]);
    let mut bits = u64::from_be_bytes(random);
    let mut text = String::from("VH");
    for n in 0..12 {
        if n % 4 == 0 {
            text.push('-');
        }
        let index = usize::try_from(bits & 31).unwrap_or_default();
        text.push(char::from(ALPHABET[index]));
        bits >>= 5;
    }
    text
}

#[cfg(test)]
#[path = "rules_tests.rs"]
mod rules_tests;
