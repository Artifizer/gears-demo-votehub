//! What makes an election valid: the shape every draft must have, and what scheduling
//! and opening ask on top (VH-ELE-003).

use chrono::{DateTime, Utc};
use toolkit_canonical_errors::CanonicalError;
use toolkit_macros::domain_model;
use uuid::Uuid;
use vh_elections_sdk::ElectionResourceError;
use vh_elections_sdk::models::{
    Election, ElectionStatus, Quorum, QuorumKind, ResultsVisibility, Secrecy,
};

use super::ports::Methods;

const MAX_TITLE: usize = 200;
const MAX_DESCRIPTION: usize = 10_000;
const MAX_LABEL: usize = 500;
const MAX_QUESTIONS: usize = 50;
const MAX_OPTIONS: usize = 100;
/// Options of all questions together. The event of an open ballot carries an answer for
/// each and must stay under Event Broker's 60 KiB, or the ballot could not be cast.
const MAX_ALL_OPTIONS: usize = 1_000;
const MAX_GROUPS: usize = 50;

/// One broken rule.
#[domain_model]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Violation {
    /// The field, for example `questions[0].title`.
    pub field: String,
    /// What is wrong, for the user.
    pub description: String,
    /// Machine-readable reason.
    pub reason: &'static str,
}

fn violation(
    field: impl Into<String>,
    description: impl Into<String>,
    reason: &'static str,
) -> Violation {
    Violation {
        field: field.into(),
        description: description.into(),
        reason,
    }
}

/// `InvalidArgument` naming every violation; `Ok` without any.
///
/// # Errors
/// See above.
pub fn accept(violations: Vec<Violation>) -> Result<(), CanonicalError> {
    let mut violations = violations.into_iter();
    let Some(first) = violations.next() else {
        return Ok(());
    };
    let error = ElectionResourceError::invalid_argument().with_field_violation(
        first.field,
        first.description,
        first.reason,
    );
    Err(violations
        .fold(error, |error, v| {
            error.with_field_violation(v.field, v.description, v.reason)
        })
        .create())
}

/// `FailedPrecondition` naming every violation; `Ok` without any.
///
/// # Errors
/// See above.
pub fn require(violations: Vec<Violation>) -> Result<(), CanonicalError> {
    let mut violations = violations.into_iter();
    let Some(first) = violations.next() else {
        return Ok(());
    };
    let error = ElectionResourceError::failed_precondition().with_precondition_violation(
        first.field,
        first.description,
        first.reason,
    );
    Err(violations
        .fold(error, |error, v| {
            error.with_precondition_violation(v.field, v.description, v.reason)
        })
        .create())
}

/// Refuses an action the election's status does not allow.
#[must_use]
pub fn wrong_status(action: &str, status: ElectionStatus) -> CanonicalError {
    ElectionResourceError::failed_precondition()
        .with_precondition_violation(
            "status",
            format!("cannot {action} an election that is {}", name(status)),
            "WRONG_STATUS",
        )
        .create()
}

/// The JSON name of a status.
#[must_use]
pub fn name(status: ElectionStatus) -> &'static str {
    match status {
        ElectionStatus::Draft => "draft",
        ElectionStatus::Scheduled => "scheduled",
        ElectionStatus::Open => "open",
        ElectionStatus::Closed => "closed",
        ElectionStatus::Released => "released",
    }
}

/// Rules every stored election follows, drafts included. A draft may be incomplete:
/// [`readiness`] checks the rest.
#[must_use]
pub fn shape(election: &Election, methods: &dyn Methods) -> Vec<Violation> {
    let mut found = Vec::new();
    text(&mut found, "title", &election.title, MAX_TITLE);
    if election.title.trim().is_empty() {
        found.push(violation("title", "a title is required", "REQUIRED"));
    }
    text(
        &mut found,
        "description",
        &election.description,
        MAX_DESCRIPTION,
    );
    if election.closes_at <= election.opens_at {
        found.push(violation(
            "closes_at",
            "the election must close after it opens",
            "INVALID_WINDOW",
        ));
    }
    found.extend(quorum(election.quorum));
    if election.secrecy == Secrecy::Secret && election.results_visibility == ResultsVisibility::Live
    {
        found.push(violation(
            "results_visibility",
            "a secret ballot shows no results before their release",
            "LIVE_SECRET_BALLOT",
        ));
    }
    too_many(
        &mut found,
        "eligible_groups",
        election.eligible_groups.len(),
        MAX_GROUPS,
    );
    let mut groups: Vec<Uuid> = election
        .eligible_groups
        .iter()
        .map(|g| g.group_id)
        .collect();
    groups.sort_unstable();
    if groups.windows(2).any(|pair| pair[0] == pair[1]) {
        found.push(violation(
            "eligible_groups",
            "a group is listed twice",
            "DUPLICATE",
        ));
    }
    too_many(
        &mut found,
        "questions",
        election.questions.len(),
        MAX_QUESTIONS,
    );
    too_many(
        &mut found,
        "questions",
        election.questions.iter().map(|q| q.options.len()).sum(),
        MAX_ALL_OPTIONS,
    );
    for (n, question) in election.questions.iter().enumerate() {
        let field = |name: &str| format!("questions[{n}].{name}");
        text(&mut found, &field("title"), &question.title, MAX_LABEL);
        text(
            &mut found,
            &field("description"),
            &question.description,
            MAX_DESCRIPTION,
        );
        if !methods.known(&question.method_type) {
            found.push(violation(
                field("method_type"),
                "no voting method with this id is installed",
                "UNKNOWN_METHOD",
            ));
        }
        too_many(
            &mut found,
            &field("options"),
            question.options.len(),
            MAX_OPTIONS,
        );
        for (o, option) in question.options.iter().enumerate() {
            text(
                &mut found,
                &field(&format!("options[{o}].label")),
                &option.label,
                MAX_LABEL,
            );
        }
    }
    found
}

/// What an election needs, on top of [`shape`], to be scheduled or opened.
#[must_use]
pub fn readiness(election: &Election, methods: &dyn Methods, now: DateTime<Utc>) -> Vec<Violation> {
    let mut found = Vec::new();
    if election.closes_at <= now {
        found.push(violation(
            "closes_at",
            "the end of the election is in the past",
            "WINDOW_PASSED",
        ));
    }
    if election.eligible_groups.is_empty() {
        found.push(violation(
            "eligible_groups",
            "choose at least one group of voters",
            "REQUIRED",
        ));
    }
    if election.questions.is_empty() {
        found.push(violation(
            "questions",
            "add at least one question",
            "REQUIRED",
        ));
    }
    for (n, question) in election.questions.iter().enumerate() {
        let field = |name: &str| format!("questions[{n}].{name}");
        if question.title.trim().is_empty() {
            found.push(violation(
                field("title"),
                "the question has no text",
                "REQUIRED",
            ));
        }
        if question.options.iter().any(|o| o.label.trim().is_empty()) {
            found.push(violation(
                field("options"),
                "an option has no text",
                "REQUIRED",
            ));
        }
        let options: Vec<Uuid> = question.options.iter().map(|o| o.id).collect();
        if let Err(problem) =
            methods.check(&question.method_type, &question.method_config, &options)
        {
            found.push(violation(
                field("method_config"),
                problem,
                "INVALID_METHOD_CONFIG",
            ));
        }
    }
    found
}

fn quorum(quorum: Quorum) -> Option<Violation> {
    let problem = match (quorum.kind, quorum.value) {
        (QuorumKind::None, None)
        | (QuorumKind::Percent, Some(1..=100))
        | (QuorumKind::Count, Some(1..=2_147_483_647)) => return None,
        (QuorumKind::None, Some(_)) => "no quorum takes no value",
        (QuorumKind::Percent, _) => "a percentage is from 1 to 100",
        (QuorumKind::Count, _) => "a number of voters is at least 1",
    };
    Some(violation("quorum.value", problem, "INVALID_QUORUM"))
}

fn text(found: &mut Vec<Violation>, field: &str, value: &str, max: usize) {
    if value.chars().count() > max {
        found.push(violation(
            field,
            format!("at most {max} characters"),
            "TOO_LONG",
        ));
    }
}

fn too_many(found: &mut Vec<Violation>, field: &str, number: usize, max: usize) {
    if number > max {
        found.push(violation(field, format!("at most {max}"), "TOO_MANY"));
    }
}

#[cfg(test)]
#[path = "rules_tests.rs"]
mod rules_tests;
