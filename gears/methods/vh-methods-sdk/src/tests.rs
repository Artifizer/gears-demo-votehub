use serde_json::{Value, json};
use uuid::Uuid;

use super::{
    MethodError, PLUGIN_TYPE, PLUGIN_TYPE_FILE, VotingMethodV1, plugin_instance, publication,
};
use toolkit_gts::gts_id;

struct Approval;

impl VotingMethodV1 for Approval {
    fn method_type(&self) -> &'static str {
        gts_id!(
            "cf.toolkit.plugins.plugin.v1~vh.votehub.methods.voting_method.v1~vh.votehub.methods.approval.v1"
        )
    }
    fn display_name(&self) -> &'static str {
        "Approval"
    }
    fn config_schema(&self) -> Value {
        json!({"type": "object"})
    }
    fn ballot_schema(&self) -> Value {
        json!({"type": "object"})
    }
    fn result_schema(&self) -> Value {
        json!({"type": "object"})
    }
    fn validate_config(&self, _: &Value, _: &[Uuid]) -> Result<(), MethodError> {
        Ok(())
    }
    fn validate_choice(&self, _: &Value, _: &[Uuid], _: &Value) -> Result<(), MethodError> {
        Err(MethodError::InvalidChoice(
            "pick at least one option".to_owned(),
        ))
    }
    fn count(&self, _: &Value, _: &[Uuid], _: &[Value]) -> Result<Value, MethodError> {
        Err(MethodError::Unimplemented("counting"))
    }
}

#[test]
fn the_instance_carries_the_schemas() {
    let instance = plugin_instance(&Approval);
    assert_eq!(instance["id"], Approval.method_type());
    assert_eq!(instance["vendor"], "vh");
    assert_eq!(instance["properties"]["display_name"], "Approval");
    for schema in ["config_schema", "ballot_schema", "result_schema"] {
        assert!(instance["properties"][schema].is_object(), "{schema}");
    }
    let (id, _) = publication(&Approval).unwrap();
    assert!(id.as_ref().starts_with(PLUGIN_TYPE));
}

#[test]
fn the_type_file_names_the_plugin_type() {
    let schema: Value = serde_json::from_str(PLUGIN_TYPE_FILE.1).unwrap();
    assert_eq!(schema["$id"], format!("gts://{PLUGIN_TYPE}"));
    assert_eq!(
        PLUGIN_TYPE_FILE.0,
        format!("schemas/types/{PLUGIN_TYPE}.schema.json")
    );
}

#[test]
fn errors_name_the_rule() {
    assert_eq!(
        MethodError::InvalidConfig("max below min".to_owned()).to_string(),
        "invalid method settings: max below min"
    );
    assert_eq!(
        Approval
            .validate_choice(&json!({}), &[], &json!({}))
            .unwrap_err()
            .to_string(),
        "invalid choice: pick at least one option"
    );
    assert_eq!(
        Approval
            .count(&json!({}), &[], &[])
            .unwrap_err()
            .to_string(),
        "counting is implemented in phase 7"
    );
}
