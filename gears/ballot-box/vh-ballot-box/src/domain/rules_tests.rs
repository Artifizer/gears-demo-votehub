use chrono::Duration;
use serde_json::json;
use uuid::Uuid;
use vh_ballot_box_sdk::models::Choice;
use vh_elections_sdk::models::Secrecy;

use super::{check, receipt};
use crate::domain::test_support::{ADA, CHAIR, FOOD, Plugins, ballot, election};

fn reasons(choices: &[Choice]) -> Vec<(String, &'static str)> {
    let questions = election(Secrecy::Open).questions;
    check(&questions, choices, &Plugins)
        .unwrap()
        .into_iter()
        .map(|v| (v.field, v.reason))
        .collect()
}

#[test]
fn every_question_is_answered_once_and_by_its_methods_rules() {
    let good = ballot(ADA).choices;
    assert_eq!(reasons(&good), []);
    assert_eq!(
        reasons(&good[..1]),
        [("choices".to_owned(), "MISSING_ANSWER")]
    );
    let mut twice = good.clone();
    twice.push(good[0].clone());
    assert_eq!(
        reasons(&twice),
        [("choices[2].question_id".to_owned(), "DUPLICATE_ANSWER")]
    );
    let mut foreign = good.clone();
    foreign[0].question_id = Uuid::from_u128(0xbad);
    assert_eq!(
        reasons(&foreign),
        [
            ("choices[0].question_id".to_owned(), "UNKNOWN_QUESTION"),
            ("choices".to_owned(), "MISSING_ANSWER"),
        ]
    );
    let mut invalid = good;
    invalid[1].value = json!({"ratings": {}});
    assert_eq!(
        reasons(&invalid),
        [("choices[1].value".to_owned(), "INVALID_CHOICE")]
    );
}

#[test]
fn a_refusal_and_a_debug_line_never_show_the_choice() {
    let secret_wish = Uuid::from_u128(0x5ec2_e700);
    let choices = [Choice {
        question_id: CHAIR,
        value: json!({"option_id": secret_wish}),
    }];
    let questions = election(Secrecy::Secret).questions;
    let found = check(&questions, &choices, &Plugins).unwrap();
    assert!(!format!("{found:?}").contains(&secret_wish.to_string()));
    let line = format!("{choices:?}");
    assert!(line.contains(&CHAIR.to_string()) && !line.contains(&secret_wish.to_string()));
}

#[test]
fn a_method_without_a_plugin_is_not_the_voters_fault() {
    let mut questions = election(Secrecy::Open).questions;
    questions[1].method_type = "unknown".to_owned();
    assert_eq!(questions[1].id, FOOD);
    assert!(check(&questions, &ballot(ADA).choices, &Plugins).is_err());
}

#[test]
fn an_election_is_open_until_its_end_even_before_the_clock_closes_it() {
    let election = election(Secrecy::Open);
    let view = vh_elections_sdk::models::VotingView {
        election_id: election.id,
        owner_tenant_id: election.owner_tenant_id,
        title: election.title,
        description: election.description,
        kind: election.kind,
        status: election.status,
        secrecy: election.secrecy,
        results_visibility: election.results_visibility,
        opens_at: election.opens_at,
        closes_at: election.closes_at,
        voter_limit: None,
        questions: election.questions,
    };
    assert!(super::is_open(&view, view.closes_at - Duration::seconds(1)));
    assert!(!super::is_open(&view, view.closes_at));
}

#[test]
fn receipts_are_readable_and_differ() {
    let receipts: std::collections::BTreeSet<String> =
        (0..1000).map(|_| receipt(Uuid::new_v4())).collect();
    assert_eq!(receipts.len(), 1000);
    for text in receipts {
        let blocks: Vec<&str> = text.split('-').collect();
        assert_eq!(blocks[0], "VH");
        assert!(blocks[1..].iter().all(|b| b.len() == 4), "{text}");
        assert!(!text.contains(['0', '1', 'I', 'O']), "{text}");
    }
    let id = Uuid::new_v4();
    assert_eq!(receipt(id), receipt(id));
}

#[test]
fn an_optional_question_may_be_left_out_but_not_answered_wrongly() {
    let mut questions = election(Secrecy::Open).questions;
    questions[1].required = false;
    let good = ballot(ADA).choices;
    let found = |choices: &[Choice]| check(&questions, choices, &Plugins).unwrap();
    assert_eq!(found(&good), []);
    assert_eq!(found(&good[..1]), []);
    assert_eq!(found(&good[1..])[0].reason, "MISSING_ANSWER");
    let mut invalid = good;
    invalid[1].value = json!({"ratings": {}});
    assert_eq!(found(&invalid)[0].reason, "INVALID_CHOICE");
}
