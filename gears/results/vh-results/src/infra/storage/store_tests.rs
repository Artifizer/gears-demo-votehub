//! The parts of the store the engine's tests do not reach.

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use async_trait::async_trait;
use toolkit_db::DbTx;
use uuid::Uuid;
use vh_elections_sdk::models::Secrecy;
use vh_gear_support::consumer::GroupStore;

use super::InTransaction;
use crate::domain::engine::Fact;
use crate::domain::ports::{Change, StoreError};
use crate::domain::test_support::{World, happened, noon};

/// A consumer position that counts its writes, or cannot be written.
struct Position {
    written: AtomicU32,
    fails: bool,
}

#[async_trait]
impl InTransaction for Position {
    async fn write(&self, _: &DbTx<'_>) -> Result<(), StoreError> {
        self.written.fetch_add(1, Ordering::SeqCst);
        if self.fails {
            return Err(StoreError::Failed("position".to_owned()));
        }
        Ok(())
    }
}

#[tokio::test]
async fn a_position_is_written_with_the_change_or_not_at_all() {
    let world = World::new(Secrecy::Open).await;
    world.apply(&happened(Fact::Opened, noon())).await;
    let position = |fails| {
        Arc::new(Position {
            written: AtomicU32::new(0),
            fails,
        })
    };
    let mut change = Change::of(world.figures().await);
    change.figures.participated = 7;
    change.event_id = Some(Uuid::from_u128(1));

    let broken = position(true);
    let written = world.store.write(Some(change.clone()), Some(broken)).await;
    assert!(written.is_err());
    assert_eq!(world.figures().await.participated, 0);

    let kept = position(false);
    let also = || Some(Arc::clone(&kept) as Arc<dyn InTransaction>);
    assert!(
        world
            .store
            .write(Some(change.clone()), also())
            .await
            .unwrap()
    );
    assert_eq!(world.figures().await.participated, 7);
    // The event again: only the position moves on.
    assert!(!world.store.write(Some(change), also()).await.unwrap());
    assert!(!world.store.write(None, also()).await.unwrap());
    assert_eq!(kept.written.load(Ordering::SeqCst), 3);
}

#[tokio::test]
async fn servers_agree_on_one_consumer_group() {
    let world = World::new(Secrecy::Open).await;
    let [first, second, third] = [1, 2, 3].map(Uuid::from_u128);
    let store = &world.store;
    assert_eq!(store.consumer_group("a").await.unwrap(), None);
    let kept = store.keep_consumer_group("a", None, first).await.unwrap();
    assert_eq!(kept, first);
    let kept = store.keep_consumer_group("a", None, second).await.unwrap();
    assert_eq!(kept, first);
    let replaced = store
        .keep_consumer_group("a", Some(first), third)
        .await
        .unwrap();
    assert_eq!(replaced, third);
    let late = store
        .keep_consumer_group("a", Some(first), second)
        .await
        .unwrap();
    assert_eq!(late, third);
}
