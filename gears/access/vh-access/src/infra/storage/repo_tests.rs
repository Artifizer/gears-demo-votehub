//! The store on an in-memory SQLite database built by the gear's migration.

use std::sync::Arc;

use sea_orm_migration::MigratorTrait;
use toolkit_db::migration_runner::run_migrations_for_testing;
use toolkit_db::{ConnectOpts, DBProvider, DbError, connect_db};
use toolkit_security::AccessScope;
use uuid::Uuid;
use vh_access_sdk::models::{NewRoleAssignment, PrincipalKind, Role};

use super::SqlAssignmentStore;
use crate::domain::ports::AssignmentStore;
use crate::infra::storage::migrations::Migrator;

const TENANT: Uuid = Uuid::from_u128(1);
const OTHER: Uuid = Uuid::from_u128(2);
const ADMIN: Uuid = Uuid::from_u128(3);

async fn store() -> SqlAssignmentStore {
    let dsn = format!(
        "sqlite:file:vh_access_{}?mode=memory&cache=shared",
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
    SqlAssignmentStore::new(Arc::new(DBProvider::<DbError>::new(db)))
}

fn assignment(kind: PrincipalKind, principal: u128, tenant_id: Uuid) -> NewRoleAssignment {
    NewRoleAssignment {
        tenant_id,
        role: Role::Voter,
        principal_kind: kind,
        principal_id: Uuid::from_u128(principal),
        collection_id: None,
    }
}

#[tokio::test]
async fn assigning_twice_keeps_one_row() {
    let store = store().await;
    let scope = AccessScope::for_tenant(TENANT);
    let wanted = assignment(PrincipalKind::User, 10, TENANT);
    let first = store.insert(&scope, wanted, ADMIN).await.unwrap();
    let second = store.insert(&scope, wanted, ADMIN).await.unwrap();
    assert_eq!(first.id, second.id);
    assert_eq!(store.list(&scope, None).await.unwrap().len(), 1);
}

#[tokio::test]
async fn held_by_finds_the_user_and_the_groups() {
    let store = store().await;
    let all = AccessScope::allow_all();
    for (kind, principal) in [
        (PrincipalKind::User, 10),
        (PrincipalKind::Group, 20),
        (PrincipalKind::User, 20),
        (PrincipalKind::Group, 30),
    ] {
        store
            .insert(&all, assignment(kind, principal, TENANT), ADMIN)
            .await
            .unwrap();
    }
    let user = Uuid::from_u128(10);
    assert_eq!(store.held_by(user, &[]).await.unwrap().len(), 1);
    let with_group = store.held_by(user, &[Uuid::from_u128(20)]).await.unwrap();
    assert_eq!(with_group.len(), 2, "{with_group:?}");
}

#[tokio::test]
async fn another_tenants_rows_are_out_of_scope() {
    let store = store().await;
    let scope = AccessScope::for_tenant(TENANT);
    let foreign = store
        .insert(
            &AccessScope::for_tenant(OTHER),
            assignment(PrincipalKind::User, 10, OTHER),
            ADMIN,
        )
        .await
        .unwrap();
    assert!(store.list(&scope, None).await.unwrap().is_empty());
    assert!(!store.delete(&scope, foreign.id).await.unwrap());
    assert!(
        store
            .insert(&scope, assignment(PrincipalKind::User, 11, OTHER), ADMIN)
            .await
            .is_err()
    );
    assert!(
        store
            .delete(&AccessScope::for_tenant(OTHER), foreign.id)
            .await
            .unwrap()
    );
}

#[tokio::test]
async fn a_manager_holds_one_row_per_collection() {
    let store = store().await;
    let scope = AccessScope::for_tenant(TENANT);
    let everywhere = NewRoleAssignment {
        role: Role::ElectionManager,
        ..assignment(PrincipalKind::User, 10, TENANT)
    };
    let limited = |collection: u128| NewRoleAssignment {
        collection_id: Some(Uuid::from_u128(collection)),
        ..everywhere
    };
    for wanted in [everywhere, limited(1), limited(2), limited(1), everywhere] {
        let stored = store.insert(&scope, wanted, ADMIN).await.unwrap();
        assert_eq!(stored.collection_id, wanted.collection_id);
    }
    let held = store.held_by(everywhere.principal_id, &[]).await.unwrap();
    assert_eq!(held.len(), 3, "{held:?}");
}
