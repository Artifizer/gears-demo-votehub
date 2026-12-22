use serde_json::json;
use uuid::Uuid;
use vh_methods_sdk::{MethodError, PLUGIN_TYPE, VotingMethodV1};

use crate::method::{METHOD_TYPE, SingleChoice};

#[test]
fn the_method_type_is_an_instance_of_the_plugin_type() {
    assert!(METHOD_TYPE.starts_with(PLUGIN_TYPE));
    assert_eq!(SingleChoice.method_type(), METHOD_TYPE);
}

fn options(n: u128) -> Vec<Uuid> {
    (1..=n).map(Uuid::from_u128).collect()
}

#[test]
fn settings_are_empty_and_two_options_are_needed() {
    let options = options(2);
    assert!(SingleChoice.validate_config(&json!({}), &options).is_ok());
    for (config, options) in [
        (json!({}), &options[..1]),
        (json!({"max": 1}), &options[..]),
        (json!(null), &options[..]),
    ] {
        let refused = SingleChoice.validate_config(&config, options);
        assert!(
            matches!(refused, Err(MethodError::InvalidConfig(_))),
            "{config}"
        );
    }
}

#[test]
fn a_choice_names_one_option_of_the_question() {
    let options = options(2);
    let check = |choice| SingleChoice.validate_choice(&json!({}), &options, &choice);
    assert!(check(json!({"option_id": options[1]})).is_ok());
    for choice in [
        json!({}),
        json!({"option_id": Uuid::from_u128(99)}),
        json!({"option_id": 1}),
        json!({"other": options[0]}),
        json!({"option_id": options[0], "note": "me"}),
        json!([options[0]]),
    ] {
        assert!(
            matches!(check(choice.clone()), Err(MethodError::InvalidChoice(_))),
            "{choice}"
        );
    }
}

#[test]
fn counting_keeps_options_without_votes() {
    let options = options(3);
    let vote = |n: usize| json!({"option_id": options[n]});
    let result = SingleChoice
        .count(&json!({}), &options, &[vote(0), vote(2), vote(0)])
        .unwrap();
    assert_eq!(result["total"], 3);
    let votes: Vec<_> = options
        .iter()
        .map(|o| result["counts"][o.to_string()].clone())
        .collect();
    assert_eq!(votes, [2, 0, 1]);
}

#[tokio::test]
async fn the_registry_admits_the_plugin_instance() {
    let documents = vec![vh_methods_sdk::publication(&SingleChoice).unwrap()];
    let extra = vh_gear_support::documents(&[vh_methods_sdk::PLUGIN_TYPE_FILE]).unwrap();
    vh_gear_support::testing::admit("method-single", documents, extra)
        .await
        .unwrap();
}

#[test]
fn results_of_two_sets_of_ballots_add_up() {
    let options: Vec<Uuid> = (1..=3).map(Uuid::from_u128).collect();
    let config = json!({});
    let choices: Vec<_> = [0, 1, 1, 0, 1]
        .map(|n| options[n])
        .map(|option| json!({"option_id": option}))
        .to_vec();
    let count = |choices: &[_]| SingleChoice.count(&config, &options, choices).unwrap();
    let merged = SingleChoice
        .merge(&count(&choices[..2]), &count(&choices[2..]))
        .unwrap();
    assert_eq!(merged, count(&choices));
}
