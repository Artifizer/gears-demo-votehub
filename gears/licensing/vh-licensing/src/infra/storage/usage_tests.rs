//! Units on an in-memory SQLite database built by the gear's migrations.

use std::sync::Arc;

use sea_orm_migration::MigratorTrait;
use toolkit_db::migration_runner::run_migrations_for_testing;
use toolkit_db::{ConnectOpts, DBProvider, DbError, connect_db};
use toolkit_security::AccessScope;
use uuid::Uuid;

use super::SqlUsageStore;
use crate::domain::ports::UsageStore;
use crate::infra::storage::migrations::Migrator;

const ACCOUNT: Uuid = Uuid::from_u128(1);
const OTHER: Uuid = Uuid::from_u128(2);

async fn store() -> SqlUsageStore {
    let dsn = format!(
        "sqlite:file:vh_usage_{}?mode=memory&cache=shared",
        Uuid::new_v4()
    );
    let options = ConnectOpts {
        max_conns: Some(1),
        min_conns: Some(1),
        ..Default::default()
    };
    let db = connect_db(&dsn, options).await.unwrap();
    run_migrations_for_testing(&db, Migrator::migrations())
        .await
        .unwrap();
    SqlUsageStore::new(Arc::new(DBProvider::<DbError>::new(db)))
}

#[tokio::test]
async fn units_run_out_at_the_limit_and_come_back() {
    let store = store().await;
    let scope = AccessScope::for_tenant(ACCOUNT);
    let election = Uuid::from_u128;
    let take = |n, limit| store.allocate(&scope, ACCOUNT, election(n), limit);
    assert!(take(10, 2).await.unwrap());
    assert!(
        take(10, 2).await.unwrap(),
        "the same election takes one unit"
    );
    assert!(take(11, 2).await.unwrap());
    assert!(!take(12, 2).await.unwrap());
    assert_eq!(store.active_elections(&scope, ACCOUNT).await.unwrap(), 2);

    store.give_back(&scope, election(10)).await.unwrap();
    store.give_back(&scope, election(10)).await.unwrap();
    assert_eq!(store.active_elections(&scope, ACCOUNT).await.unwrap(), 1);
    assert!(take(12, 2).await.unwrap());
}

#[tokio::test]
async fn a_lower_limit_refuses_new_units_and_keeps_the_held_ones() {
    let store = store().await;
    let scope = AccessScope::for_tenant(ACCOUNT);
    for n in 10..13 {
        assert!(
            store
                .allocate(&scope, ACCOUNT, Uuid::from_u128(n), 3)
                .await
                .unwrap()
        );
    }
    let held = store
        .allocate(&scope, ACCOUNT, Uuid::from_u128(10), 1)
        .await;
    assert!(held.unwrap(), "a held unit stays after a downgrade");
    let new = store
        .allocate(&scope, ACCOUNT, Uuid::from_u128(20), 1)
        .await;
    assert!(!new.unwrap());
    assert_eq!(store.active_elections(&scope, ACCOUNT).await.unwrap(), 3);
}

#[tokio::test]
async fn accounts_do_not_share_units() {
    let store = store().await;
    let (one, two) = (
        AccessScope::for_tenant(ACCOUNT),
        AccessScope::for_tenant(OTHER),
    );
    assert!(
        store
            .allocate(&one, ACCOUNT, Uuid::from_u128(10), 1)
            .await
            .unwrap()
    );
    assert!(
        store
            .allocate(&two, OTHER, Uuid::from_u128(11), 1)
            .await
            .unwrap()
    );
    // Out of scope: nothing to return.
    store.give_back(&two, Uuid::from_u128(10)).await.unwrap();
    assert_eq!(store.active_elections(&one, ACCOUNT).await.unwrap(), 1);
}
