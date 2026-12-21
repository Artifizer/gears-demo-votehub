//! The rating method: its schemas and rules.

use serde_json::{Value, json};
use toolkit_gts::gts_id;
use uuid::Uuid;
use vh_methods_sdk::{MethodError, VotingMethodV1};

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
