//! The parts of the store the domain's tests do not reach.

use std::sync::Arc;

use async_trait::async_trait;
use toolkit_db::DbTx;
use toolkit_security::AccessScope;
use uuid::Uuid;
use vh_elections_sdk::gts::events;
use vh_gear_support::consumer::GroupStore;
use vh_notifications_sdk::models::{ListQuery, Webhook};

use super::InTransaction;
use crate::domain::dispatch::delivery;
use crate::domain::ports::{Effects, NotificationStore, Outgoing, StoreError};
use crate::domain::test_support::{TENANT, World, now, webhook};

/// A consumer position that cannot be written.
struct Broken;

#[async_trait]
impl InTransaction for Broken {
    async fn write(&self, _: &DbTx<'_>) -> Result<(), StoreError> {
        Err(StoreError::Failed("position".to_owned()))
    }
}

#[tokio::test]
async fn deliveries_are_written_with_the_position_or_not_at_all() {
    let world = World::new().await;
    let event_id = Uuid::from_u128(1);
    let effects = Effects {
        event_id,
        deliveries: vec![Outgoing {
            delivery: delivery(&webhook(), events::OPENED, event_id, now()),
            body: "{}".to_owned(),
        }],
        ..Effects::default()
    };
    let written = world
        .store
        .write(Some(effects.clone()), Some(Arc::new(Broken)))
        .await;
    assert!(written.is_err());
    assert!(world.deliveries().await.is_empty());
    assert!(world.store.write(Some(effects), None).await.unwrap());
    assert_eq!(world.deliveries().await.len(), 1);
}

#[tokio::test]
async fn a_scope_hides_the_webhooks_of_other_tenants() {
    let world = World::new().await;
    world.add(&webhook()).await;
    let store = &world.store;
    let other = AccessScope::for_tenant(Uuid::from_u128(9));
    let id = webhook().id;
    assert!(store.webhook(&other, id).await.unwrap().is_none());
    let listed = store.webhooks(&other, &ListQuery::default()).await.unwrap();
    assert!(listed.items.is_empty());
    let renamed = Webhook {
        name: "Mine".to_owned(),
        ..webhook()
    };
    assert!(
        !store
            .update_webhook(&other, &renamed, 0, None)
            .await
            .unwrap()
    );
    store.delete_webhook(&other, id).await.unwrap();
    assert!(store.insert_webhook(&other, &renamed).await.is_err());

    let own = AccessScope::for_tenant(TENANT);
    assert!(store.update_webhook(&own, &renamed, 0, None).await.unwrap());
    // Changed since.
    assert!(
        !store
            .update_webhook(&own, &webhook(), 0, None)
            .await
            .unwrap()
    );
    let stored = store.webhook(&own, id).await.unwrap().unwrap();
    assert_eq!((stored.webhook, stored.revision), (renamed, 1));
}

#[tokio::test]
async fn servers_agree_on_one_consumer_group() {
    let world = World::new().await;
    let [first, second] = [1, 2].map(Uuid::from_u128);
    let store = &world.store;
    assert_eq!(store.consumer_group("a").await.unwrap(), None);
    let keep = |known, id| store.keep_consumer_group("a", known, id);
    assert_eq!(keep(None, first).await.unwrap(), first);
    assert_eq!(keep(None, second).await.unwrap(), first);
    assert_eq!(keep(Some(first), second).await.unwrap(), second);
}
