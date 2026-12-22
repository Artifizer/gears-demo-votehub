//! The multiple choice method: its schemas and rules.

use std::collections::BTreeSet;

use serde_json::{Value, json};
use toolkit_gts::gts_id;
use uuid::Uuid;
use vh_methods_sdk::{MethodError, VotingMethodV1, rules};

/// Plugin instance id of the method, a question's `method_type`.
pub const METHOD_TYPE: &str = gts_id!(
    "cf.toolkit.plugins.plugin.v1~vh.votehub.methods.voting_method.v1~vh.votehub.methods.multiple_choice.v1"
);

/// Multiple choice: between a minimum and a maximum of options per voter.
#[derive(Debug, Default, Clone, Copy)]
pub struct MultipleChoice;

impl VotingMethodV1 for MultipleChoice {
    fn method_type(&self) -> &'static str {
        METHOD_TYPE
    }

    fn display_name(&self) -> &'static str {
        "Multiple choice"
    }

    fn config_schema(&self) -> Value {
        json!({"type": "object", "additionalProperties": false, "required": ["min_choices", "max_choices"], "properties": {"min_choices": {"type": "integer", "minimum": 0}, "max_choices": {"type": "integer", "minimum": 1}}})
    }

    fn ballot_schema(&self) -> Value {
        json!({"type": "object", "additionalProperties": false, "required": ["option_ids"], "properties": {"option_ids": {"type": "array", "uniqueItems": true, "items": {"type": "string", "format": "uuid"}}}})
    }

    fn result_schema(&self) -> Value {
        json!({"type": "object", "additionalProperties": false, "required": ["counts", "total"], "properties": {"counts": {"type": "object", "additionalProperties": {"type": "integer", "minimum": 0}, "description": "Votes per option id"}, "total": {"type": "integer", "minimum": 0}}})
    }

    fn validate_config(&self, config: &Value, options: &[Uuid]) -> Result<(), MethodError> {
        rules::at_least(options, 2)?;
        let [min, max] = rules::integers(config, ["min_choices", "max_choices"])?;
        let offered = i64::try_from(options.len()).unwrap_or(i64::MAX);
        if min < 0 || max < 1 || min > max {
            return Err(MethodError::InvalidConfig(
                "max_choices must be at least 1 and not below min_choices".to_owned(),
            ));
        }
        if max > offered {
            return Err(MethodError::InvalidConfig(
                "max_choices is more than the options".to_owned(),
            ));
        }
        Ok(())
    }

    fn validate_choice(
        &self,
        config: &Value,
        options: &[Uuid],
        choice: &Value,
    ) -> Result<(), MethodError> {
        chosen(config, options, choice).map(drop)
    }

    fn count(
        &self,
        config: &Value,
        options: &[Uuid],
        choices: &[Value],
    ) -> Result<Value, MethodError> {
        let mut counts = rules::zeroes(options);
        for choice in choices {
            for option in chosen(config, options, choice)? {
                *counts.entry(option).or_default() += 1;
            }
        }
        Ok(json!({"counts": counts, "total": choices.len()}))
    }

    fn merge(&self, left: &Value, right: &Value) -> Result<Value, MethodError> {
        let (counts, total) = rules::add(left, right)?;
        Ok(json!({"counts": counts, "total": total}))
    }
}

/// The options of a choice that follows the ballot schema and the settings.
fn chosen(config: &Value, options: &[Uuid], choice: &Value) -> Result<BTreeSet<Uuid>, MethodError> {
    let [min, max] = rules::integers(config, ["min_choices", "max_choices"])?;
    let [(field, picked)] = rules::fields(choice)?;
    let picked = picked
        .as_array()
        .filter(|_| field == "option_ids")
        .ok_or_else(|| MethodError::InvalidChoice("expected a list `option_ids`".to_owned()))?;
    let distinct = picked
        .iter()
        .map(|option| rules::option(options, option))
        .collect::<Result<BTreeSet<_>, _>>()?;
    if distinct.len() != picked.len() {
        return Err(MethodError::InvalidChoice(
            "an option is chosen twice".to_owned(),
        ));
    }
    let number = i64::try_from(distinct.len()).unwrap_or(i64::MAX);
    if number < min || number > max {
        return Err(MethodError::InvalidChoice(format!(
            "choose between {min} and {max} options"
        )));
    }
    Ok(distinct)
}
