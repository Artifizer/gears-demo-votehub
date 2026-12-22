use event_broker_sdk::{EventV1, GtsTypeId};
use serde_json::{Value, json};
use uuid::Uuid;
use vh_elections_sdk::gts::{ELECTION_TYPE, events as elections};
use vh_results_sdk::gts::events as results;

use super::{happened, interests};
use crate::domain::dispatch::Fact;
use crate::domain::test_support::{ELECTION, TENANT, voter};

fn event(event_type: &str, owner: Option<Uuid>, data: Value) -> EventV1<Value> {
    let mut event = EventV1::builder_for(GtsTypeId::new(event_type), data)
        .subject_tenant(TENANT)
        .subject(ELECTION.to_string())
        .subject_type_of(GtsTypeId::new(ELECTION_TYPE));
    if let Some(owner) = owner {
        event = event.subject_owner(owner);
    }
    event.build().unwrap()
}

#[test]
fn the_events_of_the_topics_are_read() {
    let id = json!({"election_id": ELECTION});
    for (event_type, is_end) in [
        (elections::OPENED, false),
        (elections::CLOSED, true),
        (elections::RELEASED, true),
    ] {
        let read = happened(&event(event_type, None, id.clone())).unwrap();
        assert_eq!((read.election_id, read.tenant_id), (ELECTION, TENANT));
        assert!(matches!(read.fact, Fact::Lifecycle { ended, .. } if ended == is_end));
    }
    let data =
        json!({"election_id": ELECTION, "title": "Board", "closes_at": "2026-05-04T12:00:00Z"});
    let read = happened(&event(elections::INVITED, Some(voter(1)), data.clone())).unwrap();
    assert!(matches!(read.fact, Fact::Invited { voter: v, .. } if v == voter(1)));
    let read = happened(&event(
        results::RELEASED_TO_VOTER,
        Some(voter(1)),
        id.clone(),
    ))
    .unwrap();
    assert!(matches!(read.fact, Fact::Released { voter: v } if v == voter(1)));

    assert!(happened(&event(elections::INVITED, None, data)).is_none());
    assert!(happened(&event(elections::INVITED, Some(voter(1)), id.clone())).is_none());
    assert!(happened(&event(elections::SCHEDULED, None, id)).is_none());
}

#[test]
fn the_interests_name_valid_types() {
    assert_eq!(interests().unwrap().len(), 3);
}
