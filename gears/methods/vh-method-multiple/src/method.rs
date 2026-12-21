//! The multiple choice method: its schemas and rules.

use serde_json::{Value, json};
use toolkit_gts::gts_id;
use uuid::Uuid;
use vh_methods_sdk::{MethodError, VotingMethodV1};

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

    fn validate_config(&self, _config: &Value, _options: &[Uuid]) -> Result<(), MethodError> {
        Err(MethodError::Unimplemented("settings validation"))
    }

    fn validate_choice(
        &self,
        _config: &Value,
        _options: &[Uuid],
        _choice: &Value,
    ) -> Result<(), MethodError> {
        Err(MethodError::Unimplemented("choice validation"))
    }

    fn count(
        &self,
        _config: &Value,
        _options: &[Uuid],
        _choices: &[Value],
    ) -> Result<Value, MethodError> {
        Err(MethodError::Unimplemented("counting"))
    }
}
