use serde_json::json;
use uuid::Uuid;
use vh_methods_sdk::{PLUGIN_TYPE, VotingMethodV1};

use crate::method::{METHOD_TYPE, MultipleChoice};

#[test]
fn the_method_type_is_an_instance_of_the_plugin_type() {
    assert!(METHOD_TYPE.starts_with(PLUGIN_TYPE));
    assert_eq!(MultipleChoice.method_type(), METHOD_TYPE);
}

fn options(n: u128) -> Vec<Uuid> {
    (1..=n).map(Uuid::from_u128).collect()
}

fn config(min: i64, max: i64) -> serde_json::Value {
    json!({"min_choices": min, "max_choices": max})
}

#[test]
fn the_limits_fit_the_options() {
    let options = options(3);
    for (min, max, valid) in [
        (0, 3, true),
        (1, 1, true),
        (2, 1, false),
        (0, 0, false),
        (-1, 2, false),
        (1, 4, false),
    ] {
        let checked = MultipleChoice.validate_config(&config(min, max), &options);
        assert_eq!(checked.is_ok(), valid, "{min}..{max}: {checked:?}");
    }
    assert!(
        MultipleChoice
            .validate_config(&json!({"min_choices": 0}), &options)
            .is_err()
    );
}

#[test]
fn a_choice_stays_within_the_limits_without_repeats() {
    let options = options(3);
    let check = |ids: &[Uuid]| {
        MultipleChoice.validate_choice(&config(1, 2), &options, &json!({"option_ids": ids}))
    };
    assert!(check(&options[..2]).is_ok());
    assert!(check(&[]).is_err());
    assert!(check(&options).is_err());
    assert!(check(&[options[0], options[0]]).is_err());
    assert!(check(&[Uuid::from_u128(99)]).is_err());
}

#[test]
fn counting_adds_every_option_and_counts_voters_once() {
    let options = options(3);
    let result = MultipleChoice
        .count(
            &config(0, 2),
            &options,
            &[
                json!({"option_ids": [options[0], options[1]]}),
                json!({"option_ids": [options[0]]}),
                json!({"option_ids": []}),
            ],
        )
        .unwrap();
    assert_eq!(result["total"], 3);
    let votes: Vec<_> = options
        .iter()
        .map(|o| result["counts"][o.to_string()].clone())
        .collect();
    assert_eq!(votes, [2, 1, 0]);
}

#[tokio::test]
async fn the_registry_admits_the_plugin_instance() {
    let documents = vec![vh_methods_sdk::publication(&MultipleChoice).unwrap()];
    let extra = vh_gear_support::documents(&[vh_methods_sdk::PLUGIN_TYPE_FILE]).unwrap();
    vh_gear_support::testing::admit("method-multiple", documents, extra)
        .await
        .unwrap();
}

#[test]
fn results_of_two_sets_of_ballots_add_up() {
    let options: Vec<Uuid> = (1..=3).map(Uuid::from_u128).collect();
    let config = json!({"min_choices": 1, "max_choices": 2});
    let choices: Vec<_> = [0, 1, 1, 0, 1]
        .map(|n| options[n])
        .map(|option| json!({"option_ids": [option]}))
        .to_vec();
    let count = |choices: &[_]| MultipleChoice.count(&config, &options, choices).unwrap();
    let merged = MultipleChoice
        .merge(&count(&choices[..2]), &count(&choices[2..]))
        .unwrap();
    assert_eq!(merged, count(&choices));
}
