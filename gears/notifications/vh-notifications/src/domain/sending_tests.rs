use chrono::TimeDelta;
use toolkit_security::AccessScope;
use uuid::Uuid;
use vh_elections_sdk::gts::events;
use vh_notifications_sdk::models::DeliveryStatus::{Delivered, Failed, Pending};

use super::signature;
use crate::domain::mail::Template;
use crate::domain::ports::{MailError, NotificationStore, Secrets};
use crate::domain::test_support::{
    LIMIT, SECRET, World, happened, invited, lifecycle, now, webhook,
};

async fn opened(world: &World, n: u128) {
    world.apply(&happened(n, lifecycle(events::OPENED))).await;
}

#[test]
fn a_signature_covers_the_id_the_time_and_the_body() {
    // From the shell: printf '%s' 'msg_1.1614265330.{"a":1}' |
    //   openssl dgst -sha256 -hmac 'a-secret-of-the-endpoint' -binary | base64
    let made = signature(SECRET.as_bytes(), "msg_1", "1614265330", r#"{"a":1}"#);
    assert_eq!(made, EXPECTED);
}

const EXPECTED: &str = "v1,Co1vrB4ZvFrAkkYauZ+BQUcm4VVEfuOA0Is/tYKgEGk=";

#[tokio::test]
async fn a_delivery_is_signed_with_the_secret_of_the_moment() {
    let world = World::new().await;
    world.add(&webhook()).await;
    for secret in [SECRET, "the-next-secret-of-it"] {
        world
            .secrets
            .put(&webhook(), secret.to_owned())
            .await
            .unwrap();
        opened(&world, Uuid::new_v4().as_u128()).await;
        assert!(!world.sender.deliver_due(now()).await.unwrap());
        let call = world.outbound.calls.lock().unwrap().pop().unwrap();
        let header = |name| {
            let found = call.headers.iter().find(|(n, _)| *n == name);
            found.unwrap().1.clone()
        };
        let (id, at) = (header("webhook-id"), header("webhook-timestamp"));
        let expected = signature(secret.as_bytes(), &id, &at, &call.body);
        assert_eq!(header("webhook-signature"), expected);
        assert_eq!(call.url, webhook().url);
    }
    let made = world.deliveries().await;
    assert!(
        made.iter()
            .all(|d| d.status == Delivered && d.attempts == 1 && d.response_status == Some(200))
    );
}

#[tokio::test]
async fn a_failed_delivery_is_repeated_and_then_given_up() {
    let world = World::new().await;
    world.add(&webhook()).await;
    let answers = [Ok(500), Err("no connection".to_owned()), Ok(302)];
    world.outbound.answers.lock().unwrap().extend(answers);
    opened(&world, 1).await;

    let start = now();
    let mut statuses = Vec::new();
    // Not due in between.
    for minutes in [0, 0, 2, 3, 120, 600] {
        let at = start + TimeDelta::minutes(minutes);
        world.sender.deliver_due(at).await.unwrap();
        let delivery = world.deliveries().await.remove(0);
        statuses.push((delivery.status, delivery.attempts));
    }
    assert_eq!(
        statuses,
        [
            (Pending, 1),
            (Pending, 1),
            (Pending, 2),
            (Pending, 2),
            (Failed, 3),
            (Failed, 3)
        ]
    );
    let delivery = world.deliveries().await.remove(0);
    assert_eq!(delivery.next_attempt_at, None);
    let history: Vec<_> = delivery
        .history
        .iter()
        .map(|attempt| (attempt.response_status, attempt.error.as_deref()))
        .collect();
    assert_eq!(
        history,
        [
            (Some(500), None),
            (None, Some("no connection")),
            (Some(302), None)
        ]
    );
    // The receiver tells repetitions by the id.
    let calls = world.outbound.calls.lock().unwrap();
    assert!(
        calls
            .iter()
            .all(|call| call.headers[0] == calls[0].headers[0])
    );
}

#[tokio::test]
async fn a_webhook_that_is_off_or_has_no_secret_is_not_called() {
    let world = World::new().await;
    world.add(&webhook()).await;
    opened(&world, 1).await;
    world.secrets.delete(&webhook()).await.unwrap();
    world.sender.deliver_due(now()).await.unwrap();
    let delivery = world.deliveries().await.remove(0);
    assert_eq!(delivery.status, Pending);
    assert!(
        delivery.history[0]
            .error
            .as_ref()
            .unwrap()
            .contains("secret")
    );

    let everything = AccessScope::allow_all();
    let gone = world.store.delete_webhook(&everything, webhook().id);
    gone.await.unwrap();
    let later = now() + TimeDelta::minutes(5);
    world.sender.deliver_due(later).await.unwrap();
    let delivery = world.deliveries().await.remove(0);
    assert_eq!((delivery.status, delivery.attempts), (Failed, 1));
    assert!(world.outbound.calls.lock().unwrap().is_empty());
}

#[tokio::test]
async fn a_tenant_above_its_limit_waits_without_losing_an_attempt() {
    let world = World::new().await;
    world.add(&webhook()).await;
    for n in 0..=LIMIT {
        opened(&world, n.into()).await;
    }
    world.sender.deliver_due(now()).await.unwrap();
    let made = world.deliveries().await;
    let waiting: Vec<_> = made.iter().filter(|d| d.status == Pending).collect();
    assert_eq!(waiting.len(), 1);
    assert_eq!(waiting[0].attempts, 0);
    assert!(waiting[0].next_attempt_at.unwrap() > now() + TimeDelta::seconds(5));
}

#[tokio::test]
async fn one_server_takes_a_delivery() {
    let world = World::new().await;
    world.add(&webhook()).await;
    opened(&world, 1).await;
    let due = world.store.due_deliveries(now(), 10).await.unwrap();
    let (id, revision) = (due[0].outgoing.delivery.id, due[0].revision);
    let until = now() + TimeDelta::minutes(2);
    let claim = || world.store.claim_delivery(id, revision, until);
    assert!(claim().await.unwrap());
    assert!(!claim().await.unwrap());
    assert!(!world.sender.deliver_due(now()).await.unwrap());
    assert!(world.outbound.calls.lock().unwrap().is_empty());
}

#[tokio::test]
async fn mails_go_to_users_with_an_address_and_are_repeated_when_the_relay_is_down() {
    let world = World::new().await;
    world.mailer.failures.lock().unwrap().push_back(MailError {
        reason: "mail relay: refused with 421".to_owned(),
        permanent: false,
    });
    let days = TimeDelta::days;
    world.apply(&happened(1, invited(1, days(3)))).await;
    world.sender.mail_due(now()).await.unwrap();
    let first = world.messages().await.remove(0);
    assert_eq!(first.status, Pending);
    assert_eq!(first.error.as_deref(), Some("mail relay: refused with 421"));

    let later = now() + TimeDelta::minutes(2);
    world.sender.mail_due(later).await.unwrap();
    let first = world.messages().await.remove(0);
    assert_eq!((first.status, first.error), (Delivered, None));
    assert!(first.sent_at.is_some());
    let sent = world.mailer.sent.lock().unwrap().remove(0);
    assert_eq!(sent.to, "maya@example.org");

    // The reminder a day before the end, and not after it.
    world.sender.mail_due(now() + days(2)).await.unwrap();
    let sent = world.mailer.sent.lock().unwrap().remove(0);
    assert!(sent.subject.starts_with("Closes soon"));

    world.apply(&happened(2, invited(2, days(3)))).await;
    world.sender.mail_due(now()).await.unwrap();
    let failed: Vec<_> = world.messages().await;
    let failed = failed.iter().find(|m| m.status == Failed).unwrap();
    assert_eq!(failed.template, Template::Invitation.name());
    assert_eq!(
        failed.error.as_deref(),
        Some("the user has no mail address")
    );
    world.sender.mail_due(now() + days(4)).await.unwrap();
    assert!(world.mailer.sent.lock().unwrap().is_empty());
}
