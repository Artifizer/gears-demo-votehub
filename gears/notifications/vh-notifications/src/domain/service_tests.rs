//! The PDP is asked for the resource type and action of docs/arch/authorization.md §4, and
//! what callers get back.

use std::sync::Arc;

use toolkit_canonical_errors::CanonicalError;
use uuid::Uuid;
use vh_elections_sdk::gts::events;
use vh_gear_support::testing::RecordingPdp;
use vh_notifications_sdk::NotificationsApi;
use vh_notifications_sdk::gts::{DELIVERY_TYPE, MESSAGE_TYPE, WEBHOOK_TYPE};
use vh_notifications_sdk::models::{DeliveryStatus, ListQuery, NewWebhook, WebhookPatch};

use crate::contract::NotificationsLocalClient;
use crate::domain::test_support::{LIMIT, SECRET, TENANT, World, user};

fn new() -> NewWebhook {
    NewWebhook {
        owner_tenant_id: None,
        name: " Results feed ".to_owned(),
        url: "https://hooks.example.com/votes".to_owned(),
        event_types: vec![events::RELEASED.to_owned()],
        secret: SECRET.to_owned(),
    }
}

fn client(world: &World, pdp: &Arc<RecordingPdp>) -> NotificationsLocalClient {
    NotificationsLocalClient::new(Arc::new(world.service(pdp)))
}

#[tokio::test]
async fn a_webhook_is_created_changed_tested_and_deleted() {
    let world = World::new().await;
    let pdp = RecordingPdp::permitting();
    let api = client(&world, &pdp);

    let made = api.create_webhook(user(), new()).await.unwrap();
    assert_eq!(made.name, "Results feed");
    assert_eq!(made.owner_tenant_id, TENANT);
    let id = made.id;
    assert_eq!(world.secrets.0.lock().unwrap()[&id], SECRET);
    assert_eq!(api.get_webhook(user(), id).await.unwrap(), made);

    let patch = WebhookPatch {
        enabled: Some(false),
        secret: Some("the-next-secret-of-it".to_owned()),
        ..WebhookPatch::default()
    };
    let changed = api.update_webhook(user(), id, patch).await.unwrap();
    assert!(!changed.enabled);
    assert_eq!(
        world.secrets.0.lock().unwrap()[&id],
        "the-next-secret-of-it"
    );
    let listed = api.list_webhooks(user(), ListQuery::default()).await;
    assert_eq!(listed.unwrap().items, [changed]);

    // Switched off, it can still be tried.
    let tried = api.test_webhook(user(), id).await.unwrap();
    assert!(tried.test && tried.election_id.is_none());
    assert_eq!(tried.status, DeliveryStatus::Delivered);
    let call = world.outbound.calls.lock().unwrap().pop().unwrap();
    assert!(call.body.contains(r#""test":true"#));

    api.delete_webhook(user(), id).await.unwrap();
    assert!(world.secrets.0.lock().unwrap().is_empty());
    let gone = api.get_webhook(user(), id).await;
    assert!(matches!(gone, Err(CanonicalError::NotFound { .. })));
    let query = ListQuery {
        filter: Some(format!("webhook_id eq {id} and status eq 'delivered'")),
        ..ListQuery::default()
    };
    let kept = api.list_deliveries(user(), query).await.unwrap();
    assert_eq!(kept.items, [tried]);
}

#[tokio::test]
async fn a_failed_test_is_not_repeated_and_tests_count_towards_the_limit() {
    let world = World::new().await;
    let api = client(&world, &RecordingPdp::permitting());
    let id = api.create_webhook(user(), new()).await.unwrap().id;
    world.outbound.answers.lock().unwrap().push_back(Ok(503));
    let tried = api.test_webhook(user(), id).await.unwrap();
    assert_eq!(tried.status, DeliveryStatus::Failed);
    assert_eq!(tried.response_status, Some(503));
    assert_eq!(tried.next_attempt_at, None);
    for _ in 1..LIMIT {
        api.test_webhook(user(), id).await.unwrap();
    }
    let refused = api.test_webhook(user(), id).await;
    assert!(
        matches!(refused, Err(CanonicalError::ResourceExhausted { .. })),
        "{refused:?}"
    );
}

#[tokio::test]
async fn nothing_is_stored_for_an_invalid_webhook() {
    let world = World::new().await;
    let api = client(&world, &RecordingPdp::permitting());
    for wrong in [
        NewWebhook {
            url: "http://127.0.0.1/".to_owned(),
            ..new()
        },
        NewWebhook {
            secret: "short".to_owned(),
            ..new()
        },
    ] {
        let refused = api.create_webhook(user(), wrong).await;
        assert!(matches!(
            refused,
            Err(CanonicalError::InvalidArgument { .. })
        ));
    }
    assert!(world.secrets.0.lock().unwrap().is_empty());
    let query = ListQuery {
        filter: Some("url eq 'x'".to_owned()),
        ..ListQuery::default()
    };
    let refused = api.list_webhooks(user(), query).await;
    assert!(matches!(
        refused,
        Err(CanonicalError::InvalidArgument { .. })
    ));
}

#[tokio::test]
async fn every_method_asks_the_pdp() {
    let world = World::new().await;
    let pdp = RecordingPdp::permitting();
    let api = client(&world, &pdp);
    let id = api.create_webhook(user(), new()).await.unwrap().id;
    let all = ListQuery::default;
    api.list_webhooks(user(), all()).await.unwrap();
    api.get_webhook(user(), id).await.unwrap();
    let nothing = WebhookPatch::default();
    api.update_webhook(user(), id, nothing).await.unwrap();
    api.test_webhook(user(), id).await.unwrap();
    api.delete_webhook(user(), id).await.unwrap();
    api.list_deliveries(user(), all()).await.unwrap();
    api.list_messages(user(), all()).await.unwrap();

    let expected = [
        (WEBHOOK_TYPE, "configure"),
        (WEBHOOK_TYPE, "list"),
        (WEBHOOK_TYPE, "get"),
        (WEBHOOK_TYPE, "configure"),
        (WEBHOOK_TYPE, "configure"),
        (WEBHOOK_TYPE, "configure"),
        (DELIVERY_TYPE, "list"),
        (MESSAGE_TYPE, "list"),
    ];
    let expected = expected.map(|(r, a)| (r.to_owned(), a.to_owned()));
    assert_eq!(pdp.asked(), expected);
}

#[tokio::test]
async fn a_refusal_is_permission_denied() {
    let world = World::new().await;
    let api = client(&world, &RecordingPdp::denying());
    let id = Uuid::from_u128(7);
    let refused = [
        api.get_webhook(user(), id).await.err(),
        api.create_webhook(user(), new()).await.err(),
        api.list_deliveries(user(), ListQuery::default())
            .await
            .err(),
        api.list_messages(user(), ListQuery::default()).await.err(),
    ];
    for err in refused {
        assert!(
            matches!(err, Some(CanonicalError::PermissionDenied { .. })),
            "{err:?}"
        );
    }
    assert!(world.secrets.0.lock().unwrap().is_empty());
}
