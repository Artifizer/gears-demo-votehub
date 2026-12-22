//! Drafts may be incomplete; scheduling and opening name everything that is missing.

use chrono::Duration;
use serde_json::json;
use toolkit_canonical_errors::CanonicalError;
use uuid::Uuid;
use vh_elections_sdk::models::{Quorum, QuorumKind, ResultsVisibility, Secrecy};
use vh_gear_support::testing::user_context;

use super::{Violation, accept, readiness, require, shape};
use crate::domain::test_support::{Plugins, World, council, now};

fn reasons(found: &[Violation]) -> Vec<(&str, &str)> {
    found.iter().map(|v| (v.field.as_str(), v.reason)).collect()
}

#[tokio::test]
async fn a_complete_election_breaks_no_rule() {
    let world = World::new().await;
    let election = world
        .service
        .create(&user_context(), council())
        .await
        .unwrap();
    assert_eq!(shape(&election, &Plugins), []);
    assert_eq!(readiness(&election, &Plugins, now()), []);
    assert_eq!(election.title, "Student council");
}

#[tokio::test]
async fn every_broken_rule_is_named() {
    let world = World::new().await;
    let mut election = world
        .service
        .create(&user_context(), council())
        .await
        .unwrap();
    election.title = " ".to_owned();
    election.closes_at = election.opens_at;
    election.quorum = Quorum {
        kind: QuorumKind::Percent,
        value: Some(101),
    };
    election.secrecy = Secrecy::Secret;
    election.results_visibility = ResultsVisibility::Live;
    election.eligible_groups.push(election.eligible_groups[0]);
    election.questions[0].method_type = format!(
        "{}vh.votehub.methods.nothing.v1",
        vh_methods_sdk::PLUGIN_TYPE
    );
    assert_eq!(
        reasons(&shape(&election, &Plugins)),
        [
            ("title", "REQUIRED"),
            ("closes_at", "INVALID_WINDOW"),
            ("quorum.value", "INVALID_QUORUM"),
            ("results_visibility", "LIVE_SECRET_BALLOT"),
            ("eligible_groups", "DUPLICATE"),
            ("questions[0].method_type", "UNKNOWN_METHOD"),
        ]
    );
}

#[tokio::test]
async fn readiness_asks_for_the_missing_parts() {
    let world = World::new().await;
    let mut election = world
        .service
        .create(&user_context(), council())
        .await
        .unwrap();
    election.questions[0].title = String::new();
    election.questions[0].options.pop();
    election.questions[0].method_config = json!({"x": 1});
    election.eligible_groups.clear();
    let later = election.closes_at + Duration::seconds(1);
    assert_eq!(
        reasons(&readiness(&election, &Plugins, later)),
        [
            ("closes_at", "WINDOW_PASSED"),
            ("eligible_groups", "REQUIRED"),
            ("questions[0].title", "REQUIRED"),
            ("questions[0].method_config", "INVALID_METHOD_CONFIG"),
        ]
    );
    election.questions.clear();
    assert!(reasons(&readiness(&election, &Plugins, now())).contains(&("questions", "REQUIRED")));
}

#[test]
fn a_quorum_has_a_fitting_value() {
    for (kind, value, valid) in [
        (QuorumKind::None, None, true),
        (QuorumKind::None, Some(1), false),
        (QuorumKind::Percent, Some(100), true),
        (QuorumKind::Percent, None, false),
        (QuorumKind::Count, Some(1), true),
        (QuorumKind::Count, Some(0), false),
    ] {
        let found = super::quorum(Quorum { kind, value });
        assert_eq!(found.is_none(), valid, "{kind:?} {value:?}");
    }
}

#[test]
fn violations_become_one_error() {
    let two = || {
        ["a", "b"]
            .map(|field| super::violation(field, Uuid::nil().to_string(), "X"))
            .to_vec()
    };
    assert!(accept(Vec::new()).is_ok());
    assert!(require(Vec::new()).is_ok());
    assert!(matches!(
        accept(two()),
        Err(CanonicalError::InvalidArgument { .. })
    ));
    assert!(matches!(
        require(two()),
        Err(CanonicalError::FailedPrecondition { .. })
    ));
}

#[tokio::test]
async fn the_options_of_all_questions_are_limited_together() {
    let world = World::new().await;
    let mut election = world
        .service
        .create(&user_context(), council())
        .await
        .unwrap();
    let option = election.questions[0].options[0].clone();
    election.questions[0].options = vec![option; 100];
    let question = election.questions[0].clone();
    election.questions = vec![question.clone(); 10];
    assert_eq!(shape(&election, &Plugins), []);
    election.questions.push(question);
    assert_eq!(shape(&election, &Plugins).len(), 1);
}

#[tokio::test]
async fn a_question_has_a_long_text_with_a_limit() {
    let world = World::new().await;
    let mut new = council();
    new.questions[0].description = format!(" **{}** ", "x".repeat(9_996));
    let ctx = user_context();
    let election = world.service.create(&ctx, new.clone()).await.unwrap();
    let stored = world.service.get(&ctx, election.id).await.unwrap();
    assert_eq!(
        stored.questions[0].description,
        new.questions[0].description.trim()
    );
    let mut longer = stored;
    longer.questions[0].description.push('x');
    assert_eq!(
        reasons(&shape(&longer, &Plugins)),
        [("questions[0].description", "TOO_LONG")]
    );
}
