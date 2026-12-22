use event_broker_sdk::{EventV1, GtsTypeId};
use serde_json::{Value, json};
use vh_ballot_box_sdk::gts::events as ballots;
use vh_elections_sdk::gts::{ELECTION_TYPE, events as elections};

use super::{happened, interests};
use crate::domain::engine::Fact;
use crate::domain::test_support::{ADA, CHAIR, ELECTION, TENANT};

fn event(event_type: &str, subject: &str, data: Value) -> EventV1<Value> {
    EventV1::builder_for(GtsTypeId::new(event_type), data)
        .subject_tenant(TENANT)
        .subject(subject)
        .subject_type_of(GtsTypeId::new(ELECTION_TYPE))
        .build()
        .unwrap()
}

#[test]
fn an_open_ballot_brings_its_choices_and_a_secret_one_none() {
    let id = ELECTION.to_string();
    let open = json!({
        "election_id": id,
        "secret": false,
        "choices": [{"question_id": CHAIR, "choice": {"option_id": ADA}}],
    });
    let read = happened(&event(ballots::ACCEPTED, &id, open)).unwrap();
    assert_eq!(read.election_id, ELECTION);
    let Fact::Accepted(choices) = read.fact else {
        panic!("not a ballot");
    };
    assert_eq!(choices[0].question_id, CHAIR);
    assert_eq!(choices[0].value, json!({"option_id": ADA}));

    let secret = json!({"election_id": id, "secret": true});
    let read = happened(&event(ballots::ACCEPTED, &id, secret)).unwrap();
    assert!(matches!(read.fact, Fact::Accepted(choices) if choices.is_empty()));
}

#[test]
fn lifecycle_events_are_told_apart() {
    let read = |event_type| {
        let id = ELECTION.to_string();
        happened(&event(event_type, &id, json!({"election_id": id}))).map(|read| read.fact)
    };
    assert!(matches!(read(elections::OPENED), Some(Fact::Opened)));
    assert!(matches!(read(elections::CLOSED), Some(Fact::Closed)));
    assert!(matches!(read(elections::RELEASED), Some(Fact::Released)));
    assert!(read(elections::SCHEDULED).is_none());
}

#[test]
fn an_unreadable_event_is_none() {
    let id = ELECTION.to_string();
    let broken = json!({"choices": [{"question_id": "chair"}]});
    assert!(happened(&event(ballots::ACCEPTED, &id, broken)).is_none());
    let nobody = event(elections::OPENED, "someone", json!({}));
    assert!(happened(&nobody).is_none());
}

#[test]
fn the_subscriptions_are_valid() {
    assert_eq!(interests().unwrap().len(), 2);
}
