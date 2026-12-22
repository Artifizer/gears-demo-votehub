//! The store on an in-memory SQLite database built by the gear's migration.

use std::sync::Arc;

use sea_orm_migration::MigratorTrait;
use toolkit_db::migration_runner::run_migrations_for_testing;
use toolkit_db::{ConnectOpts, DBProvider, DbError, connect_db};
use toolkit_security::AccessScope;
use uuid::Uuid;
use vh_licensing_sdk::models::PlanId;

use super::SqlPlanStore;
use crate::domain::ports::PlanStore;
use crate::infra::storage::migrations::Migrator;

const ACCOUNT: Uuid = Uuid::from_u128(1);
const OTHER: Uuid = Uuid::from_u128(2);
const ADMIN: Uuid = Uuid::from_u128(3);

async fn store() -> SqlPlanStore {
    SqlPlanStore::new(database().await)
}

pub async fn database() -> Arc<DBProvider<DbError>> {
    let dsn = format!(
        "sqlite:file:vh_licensing_{}?mode=memory&cache=shared",
        Uuid::new_v4()
    );
    let db = connect_db(
        &dsn,
        ConnectOpts {
            max_conns: Some(1),
            min_conns: Some(1),
            ..Default::default()
        },
    )
    .await
    .unwrap();
    run_migrations_for_testing(&db, Migrator::migrations())
        .await
        .unwrap();
    Arc::new(DBProvider::<DbError>::new(db))
}

#[tokio::test]
async fn a_plan_is_assigned_then_changed() {
    let store = store().await;
    let scope = AccessScope::for_tenant(ACCOUNT);
    assert!(store.find(&scope, ACCOUNT).await.unwrap().is_none());
    for plan in [PlanId::ShowOfHands, PlanId::Referendum, PlanId::TownHall] {
        let held = store.assign(&scope, ACCOUNT, plan, ADMIN).await.unwrap();
        assert_eq!((held.plan, held.assigned_by), (plan, ADMIN));
    }
}

#[tokio::test]
async fn provisioning_does_not_replace_a_plan() {
    let store = store().await;
    let scope = AccessScope::for_tenant(ACCOUNT);
    store
        .assign(&scope, ACCOUNT, PlanId::TownHall, ADMIN)
        .await
        .unwrap();
    let held = store
        .assign_if_absent(&scope, ACCOUNT, PlanId::ShowOfHands, ADMIN)
        .await
        .unwrap();
    assert_eq!(held.plan, PlanId::TownHall);
}

#[tokio::test]
async fn another_account_is_out_of_scope() {
    let store = store().await;
    let other = AccessScope::for_tenant(OTHER);
    store
        .assign(&other, OTHER, PlanId::TownHall, ADMIN)
        .await
        .unwrap();
    let scope = AccessScope::for_tenant(ACCOUNT);
    assert!(store.find(&scope, OTHER).await.unwrap().is_none());
    let refused = store.assign(&scope, OTHER, PlanId::Referendum, ADMIN).await;
    assert!(refused.is_err(), "{refused:?}");
    let kept = store.find(&other, OTHER).await.unwrap().unwrap();
    assert_eq!(kept.plan, PlanId::TownHall);
}
