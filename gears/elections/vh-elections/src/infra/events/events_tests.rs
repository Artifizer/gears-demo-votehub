//! The data of every event is what its GTS type declares.

use serde_json::Value;
use vh_elections_sdk::gts::events;
use vh_gear_support::testing::user_context;

use super::event;
use crate::domain::ports::{Notice, Totals};
use crate::domain::test_support::{CALLER, World, council};

fn data(value: &Value) -> Option<&Value> {
    match value {
        Value::Object(object) => object
            .get("data")
            .filter(|data| data.get("properties").is_some())
            .or_else(|| object.values().find_map(data)),
        Value::Array(items) => items.iter().find_map(data),
        _ => None,
    }
}

/// The members the event type's schema declares for `data`.
fn declared(event_type: &str) -> Vec<String> {
    let (_, schema) = vh_gear_support::documents(crate::gts::FILES)
        .unwrap()
        .into_iter()
        .find(|(id, _)| id.as_ref() == event_type)
        .unwrap();
    let mut names: Vec<String> = data(&schema).unwrap()["properties"]
        .as_object()
        .unwrap()
        .keys()
        .cloned()
        .collect();
    names.sort();
    names
}

#[tokio::test]
async fn events_carry_exactly_the_declared_data() {
    let world = World::new().await;
    let mut election = world
        .service
        .create(&user_context(), council())
        .await
        .unwrap();
    election.eligible_count = Some(2);
    let totals = Totals {
        accepted: 1,
        eligible: 2,
        quorum_met: true,
    };
    for (notice, event_type) in [
        (Notice::Scheduled, events::SCHEDULED),
        (Notice::Unscheduled, events::UNSCHEDULED),
        (Notice::Opened, events::OPENED),
        (Notice::Closed, events::CLOSED),
        (Notice::Released(totals), events::RELEASED),
        (Notice::Invited(CALLER), events::INVITED),
    ] {
        let event = serde_json::to_value(event(&election, notice).unwrap()).unwrap();
        let mut sent: Vec<String> = event["data"].as_object().unwrap().keys().cloned().collect();
        sent.sort();
        assert_eq!(sent, declared(event_type), "{event_type}");
        assert_eq!(event["subject"], election.id.to_string());
        assert_eq!(
            event["subject_tenant"],
            election.owner_tenant_id.to_string()
        );
        let owner = event
            .get("subject_owner")
            .and_then(Value::as_str)
            .map(str::to_owned);
        let expected = matches!(notice, Notice::Invited(_)).then(|| CALLER.to_string());
        assert_eq!(owner, expected, "{event_type}");
    }
}
