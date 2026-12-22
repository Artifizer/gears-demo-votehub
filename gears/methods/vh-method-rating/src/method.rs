//! The rating method: its schemas and rules.

use std::collections::BTreeMap;

use serde_json::{Value, json};
use toolkit_gts::gts_id;
use uuid::Uuid;
use vh_methods_sdk::{MethodError, VotingMethodV1, rules};

/// Plugin instance id of the method, a question's `method_type`.
pub const METHOD_TYPE: &str = gts_id!(
    "cf.toolkit.plugins.plugin.v1~vh.votehub.methods.voting_method.v1~vh.votehub.methods.rating.v1"
);

/// Rating: a score per option on a fixed scale.
#[derive(Debug, Default, Clone, Copy)]
pub struct Rating;

impl VotingMethodV1 for Rating {
    fn method_type(&self) -> &'static str {
        METHOD_TYPE
    }

    fn display_name(&self) -> &'static str {
        "Rating"
    }

    fn config_schema(&self) -> Value {
        json!({"type": "object", "additionalProperties": false, "required": ["scale_min", "scale_max"], "properties": {"scale_min": {"type": "integer"}, "scale_max": {"type": "integer"}}})
    }

    fn ballot_schema(&self) -> Value {
        json!({"type": "object", "additionalProperties": false, "required": ["ratings"], "properties": {"ratings": {"type": "object", "additionalProperties": {"type": "integer"}, "description": "Score per option id"}}})
    }

    fn result_schema(&self) -> Value {
        json!({"type": "object", "additionalProperties": false, "required": ["averages", "counts", "total"], "properties": {"averages": {"type": "object", "additionalProperties": {"type": "number"}, "description": "Average score per option id"}, "counts": {"type": "object", "additionalProperties": {"type": "integer", "minimum": 0}, "description": "Votes per option id"}, "total": {"type": "integer", "minimum": 0}}})
    }

    fn validate_config(&self, config: &Value, options: &[Uuid]) -> Result<(), MethodError> {
        rules::at_least(options, 1)?;
        let [min, max] = rules::integers(config, ["scale_min", "scale_max"])?;
        if !(0..max).contains(&min) || max > MAX_SCORE {
            return Err(MethodError::InvalidConfig(format!(
                "the scale must grow from scale_min (0 or more) to scale_max (at most {MAX_SCORE})"
            )));
        }
        Ok(())
    }

    fn validate_choice(
        &self,
        config: &Value,
        options: &[Uuid],
        choice: &Value,
    ) -> Result<(), MethodError> {
        scores(config, options, choice).map(drop)
    }

    fn count(
        &self,
        config: &Value,
        options: &[Uuid],
        choices: &[Value],
    ) -> Result<Value, MethodError> {
        let mut counts = rules::zeroes(options);
        let mut sums: BTreeMap<Uuid, i64> = BTreeMap::new();
        for choice in choices {
            for (option, score) in scores(config, options, choice)? {
                *counts.entry(option).or_default() += 1;
                *sums.entry(option).or_default() += score;
            }
        }
        Ok(result(&sums, &counts, choices.len() as u64))
    }

    fn merge(&self, left: &Value, right: &Value) -> Result<Value, MethodError> {
        let mut together = sums(left)?;
        for (option, sum) in sums(right)? {
            *together.entry(option).or_default() += sum;
        }
        let (counts, total) = rules::add(left, right)?;
        Ok(result(&together, &counts, total))
    }
}

/// The result of the scores `sums` given by `counts` voters per option. An option nobody
/// rated has no average.
#[allow(
    clippy::cast_precision_loss,
    reason = "sums of scores up to 100 stay far below 2^52"
)]
fn result(sums: &BTreeMap<Uuid, i64>, counts: &BTreeMap<Uuid, u64>, total: u64) -> Value {
    let averages: BTreeMap<Uuid, f64> = sums
        .iter()
        .filter_map(|(option, sum)| {
            let voters = counts.get(option).copied().filter(|voters| *voters > 0)?;
            Some((*option, *sum as f64 / voters as f64))
        })
        .collect();
    json!({"averages": averages, "counts": counts, "total": total})
}

/// The sum of the scores per option: scores are integers, so an average and its voters
/// give the sum back exactly.
#[allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    reason = "sums of scores up to 100 stay far below 2^52"
)]
fn sums(result: &Value) -> Result<BTreeMap<Uuid, i64>, MethodError> {
    let averages: BTreeMap<Uuid, f64> = serde_json::from_value(result["averages"].clone())
        .map_err(|_| MethodError::UnknownResult("expected `averages`".to_owned()))?;
    let (counts, _) = rules::counted(result)?;
    Ok(averages
        .into_iter()
        .map(|(option, average)| {
            let voters = counts.get(&option).copied().unwrap_or_default();
            (option, (average * voters as f64).round() as i64)
        })
        .collect())
}

/// The highest score a scale may offer.
const MAX_SCORE: i64 = 100;

/// The score per option of a choice that follows the ballot schema and the scale. A
/// voter may leave options without a score, but not all of them.
fn scores(
    config: &Value,
    options: &[Uuid],
    choice: &Value,
) -> Result<BTreeMap<Uuid, i64>, MethodError> {
    let [min, max] = rules::integers(config, ["scale_min", "scale_max"])?;
    let [(field, ratings)] = rules::fields(choice)?;
    let ratings = ratings
        .as_object()
        .filter(|ratings| field == "ratings" && !ratings.is_empty())
        .ok_or_else(|| MethodError::InvalidChoice("expected a score per option".to_owned()))?;
    let mut scores = BTreeMap::new();
    for (option, score) in ratings {
        let option = rules::option(options, &Value::String(option.clone()))?;
        let score = score
            .as_i64()
            .filter(|score| (min..=max).contains(score))
            .ok_or_else(|| {
                MethodError::InvalidChoice(format!("a score must be from {min} to {max}"))
            })?;
        if scores.insert(option, score).is_some() {
            return Err(MethodError::InvalidChoice(
                "an option is rated twice".to_owned(),
            ));
        }
    }
    Ok(scores)
}
