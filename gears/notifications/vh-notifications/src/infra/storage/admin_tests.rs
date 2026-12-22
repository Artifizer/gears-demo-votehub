//! Webhooks and deliveries as product administrators see them.

use vh_gear_support::admin::Provider;
use vh_gear_support::testing::{
    RecordingPdp, admin_edit, assert_shows_only_its_fields, user_context,
};
use vh_product_admin_sdk::AdminResourcesV1;
use vh_product_admin_sdk::models::AdminQuery;

use super::*;
use crate::domain::test_support::{SECRET, World, happened, lifecycle, webhook};
use vh_elections_sdk::gts::events;

fn provider(world: &World) -> Provider {
    let service = Arc::new(world.service(&RecordingPdp::permitting()));
    let db = Arc::clone(&world.db);
    Provider::new("notifications", RecordingPdp::permitting().enforcer())
        .view(
            &ADMIN_WEBHOOK,
            Arc::new(AdminWebhooks {
                db: Arc::clone(&db),
                service,
            }),
        )
        .view(&ADMIN_DELIVERY, Arc::new(AdminDeliveries(db)))
}

#[tokio::test]
async fn a_webhook_is_switched_off_and_shows_no_secret() {
    let (world, ctx) = (World::new().await, user_context());
    world.add(&webhook()).await;
    let provider = provider(&world);
    let (type_id, id) = (ADMIN_WEBHOOK.type_id, webhook().id);
    let before = provider.get(&ctx, type_id, id).await.unwrap();
    assert_shows_only_its_fields(&ADMIN_WEBHOOK, &before);
    let text = serde_json::to_string(&before).unwrap();
    assert!(
        !text.contains(SECRET) && !text.contains("credential"),
        "{text}"
    );
    assert_eq!(before.data["enabled"], true);

    let off = admin_edit(before.version, 1, json!({"enabled": false}));
    let done = provider
        .update(&ctx, type_id, id, off.clone())
        .await
        .unwrap();
    assert_eq!(done.item.data["enabled"], false);
    let again = provider.update(&ctx, type_id, id, off).await.unwrap();
    assert_eq!(again.item.version, done.item.version);

    let moved = admin_edit(
        done.item.version,
        2,
        json!({"url": "https://other.example"}),
    );
    let refused = provider.update(&ctx, type_id, id, moved).await;
    assert!(matches!(
        refused,
        Err(CanonicalError::InvalidArgument { .. })
    ));
}

#[tokio::test]
async fn a_delivery_shows_how_it_went_but_not_what_was_sent() {
    let (world, ctx) = (World::new().await, user_context());
    world.add(&webhook()).await;
    assert!(world.apply(&happened(1, lifecycle(events::OPENED))).await);
    let provider = provider(&world);
    let page = provider
        .list(&ctx, ADMIN_DELIVERY.type_id, AdminQuery::default())
        .await
        .unwrap();
    let item = &page.items[0];
    assert_shows_only_its_fields(&ADMIN_DELIVERY, item);
    assert_eq!(item.data["status"], "pending");
    assert_eq!(item.data["webhook_name"], webhook().name);
    let found = provider.get(&ctx, ADMIN_DELIVERY.type_id, item.id).await;
    assert_eq!(found.unwrap(), *item);
    let endpoint = provider
        .get(&ctx, ADMIN_WEBHOOK.type_id, webhook().id)
        .await
        .unwrap();
    assert_eq!(endpoint.data["last_delivery_status"], "pending");
}
