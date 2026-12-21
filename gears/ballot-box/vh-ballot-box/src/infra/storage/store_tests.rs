//! What the tables can hold, and that the scope of the PDP guards them.

use sea_orm::{EntityTrait, Iterable};
use toolkit_db::secure::SecureEntityExt;
use toolkit_security::AccessScope;
use uuid::Uuid;
use vh_elections_sdk::models::Secrecy;

use super::super::entity::{participation, sealed_ballot};
use crate::domain::ports::{BallotStore, CastError};
use crate::domain::test_support::{ADA, ELECTION, TENANT, World, ballot, voter};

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
    let sealed = sealed_ballot::Entity::find()
        .secure()
        .scope_with(&scope)
        .one(&conn)
        .await
        .unwrap()
        .unwrap();
    assert_ne!(voted.id, sealed.id);
    assert_eq!(voted.accepted_at, None);
    let stored = format!("{sealed:?}");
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
