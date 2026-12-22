//! The single choice method: its schemas and rules.

use serde_json::{Value, json};
use toolkit_gts::gts_id;
use uuid::Uuid;
use vh_methods_sdk::{MethodError, VotingMethodV1, rules};

/// Plugin instance id of the method, a question's `method_type`.
pub const METHOD_TYPE: &str = gts_id!(
    "cf.toolkit.plugins.plugin.v1~vh.votehub.methods.voting_method.v1~vh.votehub.methods.single_choice.v1"
);

/// Single choice: one option per voter.
#[derive(Debug, Default, Clone, Copy)]
pub struct SingleChoice;

impl VotingMethodV1 for SingleChoice {
    fn method_type(&self) -> &'static str {
        METHOD_TYPE
    }

    fn display_name(&self) -> &'static str {
        "Single choice"
    }

    fn config_schema(&self) -> Value {
        json!({"type": "object", "additionalProperties": false, "properties": {}})
    }

    fn ballot_schema(&self) -> Value {
        json!({"type": "object", "additionalProperties": false, "required": ["option_id"], "properties": {"option_id": {"type": "string", "format": "uuid"}}})
    }

    fn result_schema(&self) -> Value {
        json!({"type": "object", "additionalProperties": false, "required": ["counts", "total"], "properties": {"counts": {"type": "object", "additionalProperties": {"type": "integer", "minimum": 0}, "description": "Votes per option id"}, "total": {"type": "integer", "minimum": 0}}})
    }

    fn validate_config(&self, config: &Value, options: &[Uuid]) -> Result<(), MethodError> {
        if config
            .as_object()
            .is_none_or(|settings| !settings.is_empty())
        {
            return Err(MethodError::InvalidConfig(
                "single choice takes no settings".to_owned(),
            ));
        }
        rules::at_least(options, 2)
    }

    fn validate_choice(
        &self,
        _config: &Value,
        options: &[Uuid],
        choice: &Value,
    ) -> Result<(), MethodError> {
        chosen(options, choice).map(drop)
    }

    fn count(
        &self,
        _config: &Value,
        options: &[Uuid],
        choices: &[Value],
    ) -> Result<Value, MethodError> {
        let mut counts = rules::zeroes(options);
        for choice in choices {
            *counts.entry(chosen(options, choice)?).or_default() += 1;
        }
        Ok(json!({"counts": counts, "total": choices.len()}))
    }

    fn merge(&self, left: &Value, right: &Value) -> Result<Value, MethodError> {
        let (counts, total) = rules::add(left, right)?;
        Ok(json!({"counts": counts, "total": total}))
    }
}

/// The option of a choice that follows the ballot schema.
fn chosen(options: &[Uuid], choice: &Value) -> Result<Uuid, MethodError> {
    let [(field, option)] = rules::fields(choice)?;
    if field != "option_id" {
        return Err(MethodError::InvalidChoice(
            "expected `option_id`".to_owned(),
        ));
    }
    rules::option(options, option)
}
