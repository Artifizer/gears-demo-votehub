use chrono::TimeDelta;
use serde_json::{Value, json};
use uuid::Uuid;
use vh_elections_sdk::gts::events;
use vh_notifications_sdk::models::Webhook;

use super::Fact;
use crate::domain::ports::NotificationStore;
use crate::domain::test_support::{
    DEPARTMENT, ELECTION, TENANT, World, happened, invited, lifecycle, now, voter, webhook,
};

async fn body(world: &World) -> Value {
    let due = world.store.due_deliveries(now(), 10).await.unwrap();
    serde_json::from_str(&due[0].outgoing.body).unwrap()
}

#[tokio::test]
async fn webhooks_of_the_tenant_and_above_get_the_types_they_ask_for_once() {
    let world = World::new().await;
    let other = |n, change: fn(&mut Webhook)| {
        let mut other = webhook();
        other.id = Uuid::from_u128(n);
        change(&mut other);
        other
    };
    world.add(&webhook()).await;
    let below = other(2, |w| w.owner_tenant_id = DEPARTMENT);
    world.add(&below).await;
    world.add(&other(3, |w| w.enabled = false)).await;
    let elsewhere = other(4, |w| w.owner_tenant_id = Uuid::from_u128(9));
    world.add(&elsewhere).await;
    let ends = other(5, |w| w.event_types = vec![events::CLOSED.to_owned()]);
    world.add(&ends).await;

    let opened = happened(1, lifecycle(events::OPENED));
    assert!(world.apply(&opened).await);
    assert!(!world.apply(&opened).await, "the event again");

    let made = world.deliveries().await;
    let mut to: Vec<Uuid> = made.iter().map(|d| d.webhook_id).collect();
    to.sort();
    assert_eq!(to, [below.id, webhook().id]);
    for delivery in &made {
        let owner = if delivery.webhook_id == below.id {
            DEPARTMENT
        } else {
            TENANT
        };
        assert_eq!(delivery.owner_tenant_id, owner);
        assert_eq!(delivery.election_id, Some(ELECTION));
        assert_eq!(delivery.event_id, opened.event_id);
        assert!(!delivery.test);
    }
}

#[tokio::test]
async fn a_release_carries_the_totals_unless_they_are_held_back() {
    for suppressed in [false, true] {
        let world = World::new().await;
        world.add(&webhook()).await;
        if suppressed {
            let mut results = world.platform.results.lock().unwrap();
            results.suppressed = true;
            results.questions.clear();
        }
        world.apply(&happened(1, lifecycle(events::RELEASED))).await;
        let body = body(&world).await;
        assert_eq!(body["type"], events::RELEASED);
        assert_eq!(body["tenant_id"], json!(DEPARTMENT));
        assert_eq!(body["data"]["title"], "Library board");
        assert_eq!(body["data"]["kind"], "poll");
        let results = &body["data"]["results"];
        assert_eq!(results["suppressed"], suppressed);
        let questions = results["questions"].as_array().unwrap();
        if suppressed {
            assert!(questions.is_empty());
        } else {
            let options = &questions[0]["options"];
            assert_eq!(options[0]["label"], "Ada");
            assert_eq!(options[0]["count"], 2);
            assert_eq!(options[1]["count"], 0);
        }
    }
}

#[tokio::test]
async fn voters_are_invited_and_reminded_until_the_voting_ends() {
    let world = World::new().await;
    let days = TimeDelta::days;
    world.apply(&happened(1, invited(1, days(3)))).await;
    // No time for a reminder.
    world
        .apply(&happened(2, invited(2, TimeDelta::hours(2))))
        .await;
    let planned = world.messages().await;
    let templates: Vec<_> = planned.iter().map(|m| m.template.as_str()).collect();
    assert_eq!(templates, ["invitation", "invitation", "reminder"]);
    let due_in = planned[2].due_at.unwrap() - now();
    assert!(due_in > TimeDelta::hours(47) && due_in <= days(2));

    assert!(world.apply(&happened(3, lifecycle(events::CLOSED))).await);
    assert!(world.messages().await.is_empty(), "the voting has ended");

    let released = happened(4, Fact::Released { voter: voter(1) });
    assert!(world.apply(&released).await);
    let sent = world.messages().await;
    assert_eq!(sent[0].template, "results_released");
    assert_eq!(sent[0].recipient_id, voter(1));
}

#[tokio::test]
async fn old_events_lead_to_no_mails() {
    let world = World::new().await;
    let mut late = happened(1, invited(1, TimeDelta::days(3)));
    late.at = now() - TimeDelta::days(2);
    assert!(!world.apply(&late).await);
    let over = happened(2, invited(1, TimeDelta::hours(-1)));
    assert!(!world.apply(&over).await);
    let mut release = happened(3, Fact::Released { voter: voter(1) });
    release.at = late.at;
    assert!(!world.apply(&release).await);
    assert!(world.messages().await.is_empty());
}
