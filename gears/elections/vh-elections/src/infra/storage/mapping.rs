//! Rows ↔ contract models.

use std::collections::HashMap;

use sea_orm::ActiveValue::{NotSet, Set};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;
use uuid::Uuid;
use vh_elections_sdk::models::{
    Election, ElectionOption, ElectionSummary, EligibleGroup, Question, Quorum, VoterElection,
};

use super::entity::{election, eligible_group, option, question};
use crate::domain::ports::{Change, StoreError};

/// The JSON name of a unit variant.
pub fn name<T: Serialize>(value: T) -> Result<String, StoreError> {
    match serde_json::to_value(value) {
        Ok(Value::String(name)) => Ok(name),
        other => Err(StoreError::Failed(format!("not a name: {other:?}"))),
    }
}

fn variant<T: DeserializeOwned>(name: String) -> Result<T, StoreError> {
    serde_json::from_value(Value::String(name))
        .map_err(|err| StoreError::Failed(format!("stored value: {err}")))
}

fn small(value: i64) -> u32 {
    u32::try_from(value).unwrap_or(u32::MAX)
}

fn index(position: u32) -> i32 {
    i32::try_from(position).unwrap_or(i32::MAX)
}

/// The election row of a change, or of a new draft.
pub fn election_row(change: &Change) -> Result<election::ActiveModel, StoreError> {
    let e = &change.election;
    Ok(election::ActiveModel {
        id: Set(e.id),
        owner_tenant_id: Set(e.owner_tenant_id),
        collection_group_id: Set(e.collection_group_id),
        title: Set(e.title.clone()),
        description: Set(e.description.clone()),
        kind: Set(name(e.kind)?),
        status: Set(name(e.status)?),
        secrecy: Set(name(e.secrecy)?),
        opens_at: Set(e.opens_at),
        closes_at: Set(e.closes_at),
        quorum_kind: Set(name(e.quorum.kind)?),
        quorum_value: Set(e.quorum.value.map(i64::from)),
        results_visibility: Set(name(e.results_visibility)?),
        voter_limit: Set(e.voter_limit.map(i64::from)),
        eligible_count: Set(e
            .eligible_count
            .map(|count| i64::try_from(count).unwrap_or(i64::MAX))),
        unit_held: Set(change.unit_held),
        revision: Set(change.revision + 1),
        created_at: Set(e.created_at),
        updated_at: Set(e.updated_at),
        released_at: Set(e.released_at),
        released_by: Set(e.released_by),
        last_admin_edit: change.admin_edit.map_or(NotSet, |key| Set(Some(key))),
    })
}

/// The rows of an election's questions and options.
pub fn question_rows(e: &Election) -> (Vec<question::ActiveModel>, Vec<option::ActiveModel>) {
    let questions = e
        .questions
        .iter()
        .map(|q| question::ActiveModel {
            id: Set(q.id),
            owner_tenant_id: Set(e.owner_tenant_id),
            election_id: Set(e.id),
            position: Set(index(q.position)),
            title: Set(q.title.clone()),
            description: Set(q.description.clone()),
            method_type: Set(q.method_type.clone()),
            method_config: Set(q.method_config.to_string()),
            required: Set(q.required),
        })
        .collect();
    let options = e
        .questions
        .iter()
        .flat_map(|q| {
            q.options.iter().map(|o| option::ActiveModel {
                id: Set(o.id),
                owner_tenant_id: Set(e.owner_tenant_id),
                election_id: Set(e.id),
                question_id: Set(q.id),
                position: Set(index(o.position)),
                label: Set(o.label.clone()),
            })
        })
        .collect();
    (questions, options)
}

/// The rows of an election's groups.
pub fn group_rows(e: &Election) -> Vec<eligible_group::ActiveModel> {
    e.eligible_groups
        .iter()
        .map(|g| eligible_group::ActiveModel {
            election_id: Set(e.id),
            group_id: Set(g.group_id),
            owner_tenant_id: Set(e.owner_tenant_id),
            include_subgroups: Set(g.include_subgroups),
        })
        .collect()
}

/// An election from its rows; `questions` and `options` are in display order.
pub fn election(
    row: election::Model,
    questions: Vec<question::Model>,
    options: Vec<option::Model>,
    groups: Vec<eligible_group::Model>,
) -> Result<Election, StoreError> {
    let mut by_question: HashMap<Uuid, Vec<ElectionOption>> = HashMap::new();
    for o in options {
        by_question
            .entry(o.question_id)
            .or_default()
            .push(ElectionOption {
                id: o.id,
                position: small(o.position.into()),
                label: o.label,
            });
    }
    let questions = questions
        .into_iter()
        .map(|q| {
            Ok(Question {
                options: by_question.remove(&q.id).unwrap_or_default(),
                id: q.id,
                position: small(q.position.into()),
                title: q.title,
                description: q.description,
                method_type: q.method_type,
                required: q.required,
                method_config: serde_json::from_str(&q.method_config)
                    .map_err(|err| StoreError::Failed(format!("method config: {err}")))?,
            })
        })
        .collect::<Result<_, StoreError>>()?;
    Ok(Election {
        id: row.id,
        owner_tenant_id: row.owner_tenant_id,
        collection_group_id: row.collection_group_id,
        title: row.title,
        description: row.description,
        kind: variant(row.kind)?,
        status: variant(row.status)?,
        secrecy: variant(row.secrecy)?,
        opens_at: row.opens_at,
        closes_at: row.closes_at,
        quorum: Quorum {
            kind: variant(row.quorum_kind)?,
            value: row.quorum_value.map(small),
        },
        results_visibility: variant(row.results_visibility)?,
        voter_limit: row.voter_limit.map(small),
        eligible_groups: groups
            .into_iter()
            .map(|g| EligibleGroup {
                group_id: g.group_id,
                include_subgroups: g.include_subgroups,
            })
            .collect(),
        questions,
        eligible_count: row
            .eligible_count
            .map(|count| u64::try_from(count).unwrap_or_default()),
        created_at: row.created_at,
        updated_at: row.updated_at,
        released_at: row.released_at,
        released_by: row.released_by,
    })
}

/// A list entry for staff.
pub fn summary(row: election::Model) -> Result<ElectionSummary, StoreError> {
    Ok(ElectionSummary {
        id: row.id,
        owner_tenant_id: row.owner_tenant_id,
        collection_group_id: row.collection_group_id,
        title: row.title,
        kind: variant(row.kind)?,
        status: variant(row.status)?,
        secrecy: variant(row.secrecy)?,
        opens_at: row.opens_at,
        closes_at: row.closes_at,
        quorum: Quorum {
            kind: variant(row.quorum_kind)?,
            value: row.quorum_value.map(small),
        },
        results_visibility: variant(row.results_visibility)?,
        eligible_count: row
            .eligible_count
            .map(|count| u64::try_from(count).unwrap_or_default()),
    })
}

/// A list entry for a voter.
pub fn voter_election(row: election::Model) -> Result<VoterElection, StoreError> {
    Ok(VoterElection {
        id: row.id,
        title: row.title,
        description: row.description,
        kind: variant(row.kind)?,
        status: variant(row.status)?,
        secrecy: variant(row.secrecy)?,
        opens_at: row.opens_at,
        closes_at: row.closes_at,
    })
}
