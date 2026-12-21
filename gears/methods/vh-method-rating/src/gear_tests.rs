use serde_json::json;
use uuid::Uuid;
use vh_methods_sdk::{PLUGIN_TYPE, VotingMethodV1};

use crate::method::{METHOD_TYPE, Rating};

#[test]
fn the_method_type_is_an_instance_of_the_plugin_type() {
    assert!(METHOD_TYPE.starts_with(PLUGIN_TYPE));
    assert_eq!(Rating.method_type(), METHOD_TYPE);
}

fn options(n: u128) -> Vec<Uuid> {
    (1..=n).map(Uuid::from_u128).collect()
}

fn config(min: i64, max: i64) -> serde_json::Value {
    json!({"scale_min": min, "scale_max": max})
}

#[test]
fn the_scale_grows_and_is_bounded() {
    let options = options(1);
    for (min, max, valid) in [
        (1, 5, true),
        (0, 100, true),
        (5, 5, false),
        (5, 1, false),
        (-1, 5, false),
        (0, 101, false),
    ] {
        let checked = Rating.validate_config(&config(min, max), &options);
        assert_eq!(checked.is_ok(), valid, "{min}..{max}: {checked:?}");
    }
    assert!(Rating.validate_config(&config(1, 5), &[]).is_err());
}

#[test]
fn a_choice_scores_options_on_the_scale() {
    let options = options(2);
    let check =
        |ratings| Rating.validate_choice(&config(1, 5), &options, &json!({"ratings": ratings}));
    assert!(check(json!({(options[0].to_string()): 5})).is_ok());
    for ratings in [
        json!({}),
        json!({(options[0].to_string()): 6}),
        json!({(options[0].to_string()): 2.5}),
        json!({(Uuid::from_u128(99).to_string()): 3}),
    ] {
        assert!(check(ratings.clone()).is_err(), "{ratings}");
    }
}

#[test]
fn averages_leave_out_missing_scores() {
    let options = options(2);
    let result = Rating
        .count(
            &config(1, 5),
            &options,
            &[
                json!({"ratings": {(options[0].to_string()): 5}}),
                json!({"ratings": {(options[0].to_string()): 2}}),
            ],
        )
        .unwrap();
    assert_eq!(result["averages"][options[0].to_string()], 3.5);
    assert!(result["averages"].get(options[1].to_string()).is_none());
    assert_eq!(result["counts"][options[1].to_string()], 0);
    assert_eq!(result["total"], 2);
}

#[tokio::test]
async fn the_registry_admits_the_plugin_instance() {
    let documents = vec![vh_methods_sdk::publication(&Rating).unwrap()];
    let extra = vh_gear_support::documents(&[vh_methods_sdk::PLUGIN_TYPE_FILE]).unwrap();
    vh_gear_support::testing::admit("method-rating", documents, extra)
        .await
        .unwrap();
}
