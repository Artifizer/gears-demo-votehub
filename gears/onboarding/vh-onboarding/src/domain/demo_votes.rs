//! Ballots of the demo data: cast through Ballot Box in the name of each invented voter,
//! so that turnout, tallies and events are the real ones; the organization's election
//! manager closes and releases. Nobody gets a right for it that their role does not give.
//! Choices are never logged.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use serde_json::{Map, Value, json};
use toolkit_canonical_errors::CanonicalError;
use toolkit_gts::gts_id;
use toolkit_macros::domain_model;
use toolkit_security::SecurityContext;
use uuid::Uuid;
use vh_ballot_box_sdk::models::{BallotForm, Choice, FormQuestion, NewBallot};
use vh_elections_sdk::models::ElectionStatus;

use super::platform::Platform;
use crate::demo_data::{DemoBallot, DemoElection, DemoStage};

const SINGLE_CHOICE: &str = gts_id!(
    "cf.toolkit.plugins.plugin.v1~vh.votehub.methods.voting_method.v1~vh.votehub.methods.single_choice.v1"
);
const MULTIPLE_CHOICE: &str = gts_id!(
    "cf.toolkit.plugins.plugin.v1~vh.votehub.methods.voting_method.v1~vh.votehub.methods.multiple_choice.v1"
);
const RATING: &str = gts_id!(
    "cf.toolkit.plugins.plugin.v1~vh.votehub.methods.voting_method.v1~vh.votehub.methods.rating.v1"
);

/// Username → user and their tenant.
pub type Voters = HashMap<String, (Uuid, Uuid)>;

/// Results Engine counts within seconds of the close: a minute at most, asked twice a
/// second.
const RELEASE_ATTEMPTS: u32 = 120;
const RELEASE_RETRY: Duration = Duration::from_millis(500);

/// A closed election whose results are to be released, and the manager who does it.
#[domain_model]
pub struct Release {
    election_id: Uuid,
    manager: SecurityContext,
}

/// Casts the ballots of an election and closes it when its stage asks for it. It continues
/// where an interrupted start stopped, and leaves alone what somebody moved on in the
/// meantime.
pub async fn vote_and_close(
    election: &DemoElection,
    (id, mut status): (Uuid, ElectionStatus),
    voters: &Voters,
    manager: Option<&str>,
    platform: &Arc<dyn Platform>,
) -> Result<Option<Release>, CanonicalError> {
    let manager = || {
        let name = manager.ok_or_else(|| broken("the organization names no manager"))?;
        acting_as(name, voters)
    };
    let ends = matches!(election.stage, DemoStage::Closed | DemoStage::Released);
    if status == ElectionStatus::Open {
        vote(election, id, voters, platform).await?;
        if ends {
            platform.close_election(&manager()?, id).await?;
            status = ElectionStatus::Closed;
        }
    }
    if status == ElectionStatus::Closed && election.stage == DemoStage::Released {
        return Ok(Some(Release {
            election_id: id,
            manager: manager()?,
        }));
    }
    Ok(None)
}

async fn vote(
    election: &DemoElection,
    id: Uuid,
    voters: &Voters,
    platform: &Arc<dyn Platform>,
) -> Result<(), CanonicalError> {
    // Ballots are cast in order: with the last one all are there.
    let Some(last) = election.ballots.last() else {
        return Ok(());
    };
    let form = match platform
        .ballot_form(&acting_as(&last.voter, voters)?, id)
        .await
    {
        Ok(form) => form,
        Err(CanonicalError::PermissionDenied { .. }) => {
            // It was opened before these users existed; its voters are fixed since then.
            tracing::info!(election_id = %id, "demo voters are not in the election");
            return Ok(());
        }
        Err(err) => return Err(err),
    };
    if form.participation.is_some() {
        return Ok(());
    }
    for ballot in &election.ballots {
        let cast = platform
            .cast_ballot(
                &acting_as(&ballot.voter, voters)?,
                id,
                choices(ballot, &form)?,
            )
            .await;
        match cast {
            Ok(()) | Err(CanonicalError::AlreadyExists { .. }) => {}
            Err(err) => return Err(err),
        }
    }
    Ok(())
}

/// Releases the results once Results Engine has counted the ballots.
pub async fn release(
    release: &Release,
    platform: &Arc<dyn Platform>,
) -> Result<(), CanonicalError> {
    let mut attempt = 1;
    loop {
        let released = platform
            .release_election(&release.manager, release.election_id)
            .await;
        match released {
            Err(CanonicalError::FailedPrecondition { .. }) if attempt < RELEASE_ATTEMPTS => {
                attempt += 1;
                tokio::time::sleep(RELEASE_RETRY).await;
            }
            done => return done,
        }
    }
}

/// The context of a user, as their sign-in would make it.
fn acting_as(username: &str, voters: &Voters) -> Result<SecurityContext, CanonicalError> {
    let &(id, tenant_id) = voters
        .get(username)
        .ok_or_else(|| broken("a voter or manager is not a user of the organization"))?;
    SecurityContext::builder()
        .subject_id(id)
        .subject_tenant_id(tenant_id)
        .build()
        .map_err(|_| broken("a demo user has no valid identity"))
}

fn choices(ballot: &DemoBallot, form: &BallotForm) -> Result<NewBallot, CanonicalError> {
    if ballot.answers.len() != form.questions.len() {
        return Err(broken(
            "a ballot has another number of answers than questions",
        ));
    }
    let mut choices = Vec::new();
    for (question, answer) in form.questions.iter().zip(&ballot.answers) {
        if !answer.is_empty() {
            choices.push(Choice {
                question_id: question.id,
                value: value(question, answer)?,
            });
        }
    }
    Ok(NewBallot { choices })
}

/// The choice as the question's method expects it.
fn value(question: &FormQuestion, answer: &[u32]) -> Result<Value, CanonicalError> {
    let wrong = || broken("an answer does not fit its question");
    if question.method_type == RATING {
        if answer.len() != question.options.len() {
            return Err(wrong());
        }
        let ratings: Map<String, Value> = question
            .options
            .iter()
            .zip(answer)
            .map(|(option, score)| (option.id.to_string(), json!(score)))
            .collect();
        return Ok(json!({ "ratings": ratings }));
    }
    let chosen = answer
        .iter()
        .map(|&position| {
            let option = question.options.get(usize::try_from(position).ok()?)?;
            Some(option.id)
        })
        .collect::<Option<Vec<Uuid>>>()
        .ok_or_else(wrong)?;
    match (question.method_type.as_str(), chosen.as_slice()) {
        (SINGLE_CHOICE, [option]) => Ok(json!({ "option_id": option })),
        (MULTIPLE_CHOICE, _) => Ok(json!({ "option_ids": chosen })),
        _ => Err(wrong()),
    }
}

fn broken(what: &str) -> CanonicalError {
    CanonicalError::internal(format!("demo data: {what}")).create()
}
