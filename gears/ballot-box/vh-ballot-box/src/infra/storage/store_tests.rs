//! What the tables can hold, and that the scope of the PDP guards them.

use sea_orm::{EntityTrait, Iterable};
use toolkit_db::secure::SecureEntityExt;
use toolkit_security::AccessScope;
use uuid::Uuid;
use vh_elections_sdk::models::Secrecy;

use super::super::entity::{participation, pending_ballot, sealed_ballot};
use crate::domain::ports::{BallotStore, CastError};
use crate::domain::test_support::{ADA, ELECTION, GRACE, TENANT, World, ballot, voter};

/// ADR-0006 "Confirmation": the stored choices of a secret ballot have no voter, time or
/// sequence.
#[test]
fn a_sealed_ballot_has_no_column_that_leads_to_its_voter() {
    let columns: Vec<String> = sealed_ballot::Column::iter()
        .map(|column| format!("{column:?}"))
        .collect();
    assert_eq!(
        columns,
        ["Id", "OwnerTenantId", "ElectionId", "ChoicesJson"]
    );
}

#[tokio::test]
async fn a_secret_ballot_shares_no_value_with_its_participation() {
    let world = World::new(Secrecy::Secret).await;
    world
        .service
        .cast(&voter(1), ELECTION, ballot(ADA))
        .await
        .unwrap();
    let scope = AccessScope::for_tenant(TENANT);
    let conn = world.db.conn().unwrap();
    let voted = participation::Entity::find()
        .secure()
        .scope_with(&scope)
        .one(&conn)
        .await
        .unwrap()
        .unwrap();
    let pending = pending_ballot::Entity::find()
        .secure()
        .scope_with(&scope)
        .one(&conn)
        .await
        .unwrap()
        .unwrap();
    assert_ne!(voted.id, pending.id);
    assert_eq!(voted.accepted_at, None);
    let stored = format!("{pending:?}");
    for trace in [voted.id, voted.voter_id] {
        assert!(!stored.contains(&trace.to_string()));
    }
}

#[tokio::test]
async fn a_scope_of_another_tenant_neither_writes_nor_reads() {
    let world = World::new(Secrecy::Open).await;
    world
        .service
        .cast(&voter(1), ELECTION, ballot(ADA))
        .await
        .unwrap();
    let foreign = AccessScope::for_tenant(Uuid::from_u128(0xbad));
    let mut other = world.events.ballots.lock().unwrap()[0].clone();
    other.voter_id = Uuid::from_u128(2);
    other.participation_id = Uuid::new_v4();
    assert!(matches!(
        world.store.cast(&foreign, other).await,
        Err(CastError::Store(_))
    ));
    let seen = world
        .store
        .participation(&foreign, ELECTION, Uuid::from_u128(1))
        .await
        .unwrap();
    assert_eq!(seen, None);
    let count = world.store.count(&foreign, ELECTION, false).await.unwrap();
    assert_eq!((count.participations, count.ballots), (0, 0));
}

async fn pending(world: &World) -> Vec<pending_ballot::Model> {
    let conn = world.db.conn().unwrap();
    pending_ballot::Entity::find()
        .secure()
        .scope_with(&AccessScope::for_tenant(TENANT))
        .all(&conn)
        .await
        .unwrap()
}

/// In the order of the table, not of the ids.
async fn sealed(world: &World) -> Vec<sealed_ballot::Model> {
    let conn = world.db.conn().unwrap();
    sealed_ballot::Entity::find()
        .secure()
        .scope_with(&AccessScope::for_tenant(TENANT))
        .all(&conn)
        .await
        .unwrap()
}

/// ADR-0006: a ballot shares a transaction with its participation only while it is
/// encrypted.
#[tokio::test]
async fn secret_choices_are_unreadable_until_all_are_mixed_after_the_close() {
    let world = World::new(Secrecy::Secret).await;
    for n in 1..=20 {
        let choice = if n % 2 == 0 { ADA } else { GRACE };
        world
            .service
            .cast(&voter(n), ELECTION, ballot(choice))
            .await
            .unwrap();
    }
    let before = pending(&world).await;
    assert_eq!((before.len(), sealed(&world).await.len()), (20, 0));
    for row in &before {
        let text = String::from_utf8_lossy(&row.choices_sealed).into_owned();
        assert!(![ADA, GRACE].iter().any(|id| text.contains(&id.to_string())));
    }

    let scope = AccessScope::for_tenant(TENANT);
    let read = world.store.ballots(&scope, ELECTION, true, None, 100);
    assert_eq!(read.await.unwrap().len(), 20);
    assert!(pending(&world).await.is_empty());
    let after = sealed(&world).await;
    assert_eq!(after.len(), 20);
    assert!(
        after
            .iter()
            .all(|row| before.iter().all(|b| b.id != row.id))
    );
    assert!(
        after.is_sorted_by_key(|row| row.id),
        "written in random order"
    );
    let ada = after
        .iter()
        .filter(|row| row.choices_json.contains(&ADA.to_string()));
    assert_eq!(ada.count(), 10);
}

#[tokio::test]
async fn a_ballot_accepted_during_the_close_is_mixed_with_all_others() {
    let world = World::new(Secrecy::Secret).await;
    let scope = AccessScope::for_tenant(TENANT);
    for n in 1..=3 {
        world
            .service
            .cast(&voter(n), ELECTION, ballot(ADA))
            .await
            .unwrap();
    }
    let read = || world.store.ballots(&scope, ELECTION, true, None, 100);
    let first = read().await.unwrap();
    // Nothing changes while nothing is pending: pages of one reading fit together.
    let again = read().await.unwrap();
    assert!(first.iter().map(|b| b.id).eq(again.iter().map(|b| b.id)));

    world
        .service
        .cast(&voter(4), ELECTION, ballot(GRACE))
        .await
        .unwrap();
    let count = world.store.count(&scope, ELECTION, true).await.unwrap();
    assert_eq!((count.participations, count.ballots), (4, 4));
    let second = read().await.unwrap();
    assert_eq!(second.len(), 4);
    assert!(second.iter().all(|b| first.iter().all(|f| f.id != b.id)));
}
