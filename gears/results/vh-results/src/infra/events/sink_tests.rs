use serde_json::{Value, json};
use uuid::Uuid;
use vh_elections_sdk::models::Secrecy;
use vh_results_sdk::gts::events;

use super::event;
use crate::domain::ports::Notice;
use crate::domain::test_support::{ADA, CHAIR, ELECTION, TENANT, World, noon, seconds};

async fn published(notice: Notice) -> Value {
    let world = World::new(Secrecy::Open).await;
    world.apply(&world.cast(ADA, 4, noon())).await;
    world.close(noon()).await;
    world.engine.run_due(noon() + seconds(2)).await.unwrap();
    serde_json::to_value(event(&world.figures().await, notice).unwrap()).unwrap()
}

#[tokio::test]
async fn turnout_has_absolute_values_and_a_sequence() {
    let event = published(Notice::Turnout).await;
    assert_eq!(event["type"], events::TURNOUT_UPDATED);
    assert_eq!(event["subject"], ELECTION.to_string());
    assert_eq!(event["subject_tenant"], TENANT.to_string());
    assert_eq!(event["data"]["accepted"], 1);
    assert_eq!(event["data"]["eligible"], 5);
    assert!(event["data"]["seq"].as_u64().unwrap() > 1);
}

#[tokio::test]
async fn a_tally_has_the_counts_of_every_question() {
    let event = published(Notice::PublicTally).await;
    assert_eq!(event["type"], events::PUBLIC_TALLY_UPDATED);
    let tallies = event["data"]["tallies"].as_array().unwrap();
    assert_eq!(tallies.len(), 2);
    assert_eq!(tallies[0]["question_id"], CHAIR.to_string());
    assert_eq!(tallies[0]["counts"][ADA.to_string()], 1);
}

#[tokio::test]
async fn the_outcome_says_whether_the_quorum_is_met() {
    let event = published(Notice::Reconciled).await;
    assert_eq!(
        event["data"],
        json!({
            "election_id": ELECTION,
            "status": "matched",
            "accepted_total": 1,
            "eligible_total": 5,
            "quorum_met": false,
        })
    );
}

#[tokio::test]
async fn a_release_is_addressed_to_its_voter_and_says_nothing_else() {
    let voter = Uuid::from_u128(3);
    let event = published(Notice::ReleasedTo(voter)).await;
    assert_eq!(event["subject_owner"], voter.to_string());
    assert_eq!(event["data"], json!({"election_id": ELECTION}));
}
