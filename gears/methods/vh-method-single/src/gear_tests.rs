use serde_json::json;
use vh_methods_sdk::{MethodError, PLUGIN_TYPE, VotingMethodV1};

use crate::method::{METHOD_TYPE, SingleChoice};

#[test]
fn the_method_type_is_an_instance_of_the_plugin_type() {
    assert!(METHOD_TYPE.starts_with(PLUGIN_TYPE));
    assert_eq!(SingleChoice.method_type(), METHOD_TYPE);
}

#[test]
fn the_rules_arrive_in_phase_7() {
    let method = SingleChoice;
    assert!(matches!(
        method.validate_config(&json!({}), &[]),
        Err(MethodError::Unimplemented(_))
    ));
    assert!(matches!(
        method.validate_choice(&json!({}), &[], &json!({})),
        Err(MethodError::Unimplemented(_))
    ));
    assert!(matches!(
        method.count(&json!({}), &[], &[]),
        Err(MethodError::Unimplemented(_))
    ));
}

#[tokio::test]
async fn the_registry_admits_the_plugin_instance() {
    let documents = vec![vh_methods_sdk::publication(&SingleChoice).unwrap()];
    let extra = vh_gear_support::documents(&[vh_methods_sdk::PLUGIN_TYPE_FILE]).unwrap();
    vh_gear_support::testing::admit("method-single", documents, extra)
        .await
        .unwrap();
}
