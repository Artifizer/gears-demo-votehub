//! Counting ballots into tallies (VH-RES-010, VH-RES-012). Errors never quote a choice.

use std::collections::HashMap;

use serde_json::Value;
use toolkit_canonical_errors::CanonicalError;
use uuid::Uuid;
use vh_ballot_box_sdk::models::Choice;
use vh_elections_sdk::models::{Election, Quorum, QuorumKind};

use super::ports::{Methods, Tally};

/// Tallies of an election before the first ballot.
///
/// # Errors
/// `Internal` when no plugin serves a question's method.
pub fn empty(methods: &dyn Methods, election: &Election) -> Result<Vec<Tally>, CanonicalError> {
    let mut questions: Vec<_> = election.questions.iter().collect();
    questions.sort_by_key(|question| question.position);
    questions
        .into_iter()
        .map(|question| {
            let options: Vec<Uuid> = question.options.iter().map(|option| option.id).collect();
            let outcome = methods
                .count(
                    &question.method_type,
                    &question.method_config,
                    &options,
                    &[],
                )
                .map_err(|rule| not_counted(&rule))?;
            Ok(Tally {
                question_id: question.id,
                method_type: question.method_type.clone(),
                method_config: question.method_config.clone(),
                required: question.required,
                options,
                outcome,
            })
        })
        .collect()
}

/// `tallies` with the ballots added.
///
/// # Errors
/// `Internal` when a method refuses a stored choice or result.
pub fn add(
    methods: &dyn Methods,
    tallies: &[Tally],
    ballots: Vec<Vec<Choice>>,
) -> Result<Vec<Tally>, CanonicalError> {
    let mut chosen: HashMap<Uuid, Vec<Value>> = HashMap::new();
    for choice in ballots.into_iter().flatten() {
        chosen
            .entry(choice.question_id)
            .or_default()
            .push(choice.value);
    }
    tallies
        .iter()
        .map(|tally| {
            let choices = chosen.remove(&tally.question_id).unwrap_or_default();
            let more = methods
                .count(
                    &tally.method_type,
                    &tally.method_config,
                    &tally.options,
                    &choices,
                )
                .map_err(|rule| not_counted(&rule))?;
            let outcome = methods
                .merge(&tally.method_type, &tally.outcome, &more)
                .map_err(|rule| not_counted(&rule))?;
            Ok(Tally {
                outcome,
                ..tally.clone()
            })
        })
        .collect()
}

/// `tallies` without a ballot.
///
/// # Errors
/// `Internal` when no plugin serves a method.
pub fn cleared(methods: &dyn Methods, tallies: &[Tally]) -> Result<Vec<Tally>, CanonicalError> {
    tallies
        .iter()
        .map(|tally| {
            let outcome = methods
                .count(
                    &tally.method_type,
                    &tally.method_config,
                    &tally.options,
                    &[],
                )
                .map_err(|rule| not_counted(&rule))?;
            Ok(Tally {
                outcome,
                ..tally.clone()
            })
        })
        .collect()
}

/// Whether every required question was counted on exactly `ballots` ballots, and an
/// optional one on no more.
#[must_use]
pub fn all_counted(tallies: &[Tally], ballots: u64) -> bool {
    tallies.iter().all(|tally| {
        tally.outcome["total"].as_u64().is_some_and(|total| {
            if tally.required {
                total == ballots
            } else {
                total <= ballots
            }
        })
    })
}

/// Voters needed for the quorum, rounded up; 0 without a quorum.
#[must_use]
pub fn quorum_votes(quorum: Quorum, eligible: u64) -> u64 {
    let value = u64::from(quorum.value.unwrap_or_default());
    match quorum.kind {
        QuorumKind::None => 0,
        QuorumKind::Percent => (eligible * value).div_ceil(100),
        QuorumKind::Count => value,
    }
}

fn not_counted(rule: &str) -> CanonicalError {
    CanonicalError::internal(format!("ballots cannot be counted: {rule}")).create()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn an_optional_question_may_be_counted_on_fewer_ballots() {
        let tally = |required, total| Tally {
            question_id: Uuid::nil(),
            method_type: String::new(),
            method_config: Value::Null,
            required,
            options: Vec::new(),
            outcome: json!({ "total": total }),
        };
        for (required, total, counted) in [
            (true, 3, true),
            (true, 2, false),
            (false, 2, true),
            (false, 0, true),
            (false, 4, false),
        ] {
            assert_eq!(all_counted(&[tally(required, total)], 3), counted);
        }
    }
}
