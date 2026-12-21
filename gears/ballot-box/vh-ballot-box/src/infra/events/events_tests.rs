use serde_json::json;
use vh_elections_sdk::models::Secrecy;

use super::event;
use crate::domain::test_support::{ADA, ELECTION, TENANT, World, ballot, voter};

async fn published(secrecy: Secrecy) -> serde_json::Value {
    let world = World::new(secrecy).await;
    world
        .service
        .cast(&voter(1), ELECTION, ballot(ADA))
        .await
        .unwrap();
    let ballots = world.events.ballots.lock().unwrap();
    serde_json::to_value(event(&ballots[0]).unwrap()).unwrap()
}

#[tokio::test]
async fn an_open_ballots_event_has_its_choices_and_no_voter() {
    let event = published(Secrecy::Open).await;
    assert_eq!(event["subject"], ELECTION.to_string());
    assert_eq!(event["subject_tenant"], TENANT.to_string());
    assert_eq!(
        event["data"]["choices"][0]["choice"],
        json!({"option_id": ADA})
    );
    let voter_id = voter(1).subject_id().to_string();
    assert!(!event.to_string().contains(&voter_id));
}

#[tokio::test]
async fn a_secret_ballots_event_says_only_that_there_is_one_more() {
    let event = published(Secrecy::Secret).await;
    assert_eq!(
        event["data"],
        json!({"election_id": ELECTION, "secret": true})
    );
    let text = event.to_string();
    assert!(!text.contains(&voter(1).subject_id().to_string()));
    assert!(!text.contains(&ADA.to_string()));
}
