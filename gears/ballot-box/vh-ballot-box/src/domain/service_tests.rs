use std::collections::BTreeSet;
use std::sync::Arc;

use chrono::{Duration, Utc};
use toolkit_canonical_errors::CanonicalError;
use toolkit_gts::gts_id;
use uuid::Uuid;
use vh_ballot_box_sdk::BallotBoxApi;
use vh_ballot_box_sdk::models::{NewBallot, PageQuery};
use vh_elections_sdk::models::{ElectionStatus, Secrecy};
use vh_gear_support::testing::RecordingPdp;

use crate::contract::BallotBoxLocalClient;
use crate::domain::test_support::{ADA, ELECTION, GRACE, World, ballot, voter};

#[tokio::test]
async fn an_open_ballot_is_accepted_once_and_shown_to_its_voter() {
    let world = World::new(Secrecy::Open).await;
    let service = &world.service;
    let before = service.form(&voter(1), ELECTION).await.unwrap();
    assert_eq!((before.questions.len(), before.participation), (2, None));

    let receipt = service
        .cast(&voter(1), ELECTION, ballot(ADA))
        .await
        .unwrap();
    let again = service.cast(&voter(1), ELECTION, ballot(GRACE)).await;
    assert!(
        matches!(again, Err(CanonicalError::AlreadyExists { .. })),
        "{again:?}"
    );

    let after = service.form(&voter(1), ELECTION).await.unwrap();
    let participation = after.participation.unwrap();
    assert_eq!(participation.receipt, receipt.receipt);
    assert_eq!(participation.cast_at, Some(receipt.cast_at));
    assert_eq!(after.own_choices, Some(ballot(ADA).choices));
    let other = service.form(&voter(2), ELECTION).await.unwrap();
    assert!(other.participation.is_none() && other.own_choices.is_none());
    assert_eq!(world.events.ballots.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn a_secret_ballot_leaves_a_day_and_a_receipt_only() {
    let world = World::new(Secrecy::Secret).await;
    let service = &world.service;
    let receipt = service
        .cast(&voter(1), ELECTION, ballot(ADA))
        .await
        .unwrap();
    let form = service.form(&voter(1), ELECTION).await.unwrap();
    let participation = form.participation.unwrap();
    assert_eq!(participation.receipt, receipt.receipt);
    assert_eq!(participation.cast_on, receipt.cast_at.date_naive());
    assert_eq!(participation.cast_at, None);
    assert!(form.own_choices.is_none());

    world.change(|e| e.status = ElectionStatus::Closed);
    let stored = service
        .sealed(&voter(1), ELECTION, PageQuery::default())
        .await
        .unwrap();
    assert_eq!(stored.items.len(), 1);
    assert_eq!(stored.items[0].voter_id, None);
    assert_eq!(stored.items[0].choices, ballot(ADA).choices);
}

#[tokio::test]
async fn a_ballot_sent_many_times_at_once_counts_once() {
    let world = World::new(Secrecy::Open).await;
    let mut requests = tokio::task::JoinSet::new();
    for _ in 0..20 {
        let service = Arc::clone(&world.service);
        requests.spawn(async move { service.cast(&voter(1), ELECTION, ballot(ADA)).await });
    }
    let mut accepted = 0;
    for result in requests.join_all().await {
        match result {
            Ok(_) => accepted += 1,
            Err(err) => assert!(
                matches!(err, CanonicalError::AlreadyExists { .. }),
                "{err:?}"
            ),
        }
    }
    assert_eq!(accepted, 1);
    let counts = world.service.counts(&voter(1), ELECTION).await.unwrap();
    assert_eq!((counts.participations, counts.sealed_ballots), (1, 1));
}

#[tokio::test]
async fn the_plans_voter_limit_holds_and_can_be_raised() {
    let world = World::new(Secrecy::Secret).await;
    world.change(|e| e.voter_limit = Some(2));
    let cast = |n| {
        let service = Arc::clone(&world.service);
        async move { service.cast(&voter(n), ELECTION, ballot(ADA)).await }
    };
    cast(1).await.unwrap();
    cast(2).await.unwrap();
    let full = cast(3).await;
    assert!(
        matches!(full, Err(CanonicalError::ResourceExhausted { .. })),
        "{full:?}"
    );
    let form = world.service.form(&voter(3), ELECTION).await.unwrap();
    assert!(form.voter_limit_reached && form.participation.is_none());
    // The refused ballot left nothing behind: the voter can vote after an upgrade.
    world.change(|e| e.voter_limit = Some(3));
    cast(3).await.unwrap();
    let counts = world.service.counts(&voter(1), ELECTION).await.unwrap();
    assert_eq!((counts.participations, counts.sealed_ballots), (3, 3));
}

#[tokio::test]
async fn ballots_are_accepted_only_while_the_election_is_open() {
    let world = World::new(Secrecy::Open).await;
    world.change(|e| e.closes_at = Utc::now() - Duration::seconds(1));
    let late = world.service.cast(&voter(1), ELECTION, ballot(ADA)).await;
    assert!(
        matches!(late, Err(CanonicalError::FailedPrecondition { .. })),
        "{late:?}"
    );
    world.change(|e| e.status = ElectionStatus::Closed);
    let closed = world.service.cast(&voter(1), ELECTION, ballot(ADA)).await;
    assert!(matches!(
        closed,
        Err(CanonicalError::FailedPrecondition { .. })
    ));
    let form = world.service.form(&voter(1), ELECTION).await.unwrap();
    assert_eq!(form.status, ElectionStatus::Closed);
}

#[tokio::test]
async fn strangers_and_incomplete_ballots_are_refused() {
    let world = World::new(Secrecy::Open).await;
    let service = &world.service;
    let stranger = service.cast(&voter(100), ELECTION, ballot(ADA)).await;
    assert!(matches!(
        stranger,
        Err(CanonicalError::PermissionDenied { .. })
    ));
    let elsewhere = service
        .cast(&voter(1), Uuid::from_u128(0xbad), ballot(ADA))
        .await;
    assert!(matches!(elsewhere, Err(CanonicalError::NotFound { .. })));
    let empty = service
        .cast(&voter(1), ELECTION, NewBallot::default())
        .await;
    assert!(matches!(empty, Err(CanonicalError::InvalidArgument { .. })));
    assert!(world.announced().is_empty());
}

#[tokio::test]
async fn without_its_event_a_ballot_is_not_stored() {
    let world = World::new(Secrecy::Open).await;
    *world.events.down.lock().unwrap() = true;
    let refused = world.service.cast(&voter(1), ELECTION, ballot(ADA)).await;
    assert!(
        matches!(refused, Err(CanonicalError::ServiceUnavailable { .. })),
        "{refused:?}"
    );
    *world.events.down.lock().unwrap() = false;
    world
        .service
        .cast(&voter(1), ELECTION, ballot(ADA))
        .await
        .unwrap();
}

#[tokio::test]
async fn secret_ballots_are_read_after_the_close_page_by_page() {
    let world = World::new(Secrecy::Secret).await;
    for n in 1..=5 {
        world
            .service
            .cast(&voter(n), ELECTION, ballot(GRACE))
            .await
            .unwrap();
    }
    let page = |cursor| {
        let query = PageQuery {
            limit: Some(2),
            cursor,
        };
        let service = Arc::clone(&world.service);
        async move { service.sealed(&voter(1), ELECTION, query).await }
    };
    assert!(matches!(
        page(None).await,
        Err(CanonicalError::FailedPrecondition { .. })
    ));
    world.change(|e| e.status = ElectionStatus::Closed);
    let mut ids = BTreeSet::new();
    let mut cursor = None;
    for size in [2, 2, 1] {
        let next = page(cursor).await.unwrap();
        assert_eq!(next.items.len(), size);
        assert!(next.items.iter().all(|b| b.voter_id.is_none()));
        ids.extend(next.items.iter().map(|b| b.id));
        cursor = next.next_cursor;
    }
    assert_eq!(cursor, None);
    assert_eq!(ids.len(), 5);
    assert!(matches!(
        page(Some("nonsense".to_owned())).await,
        Err(CanonicalError::InvalidArgument { .. })
    ));
}

#[tokio::test]
async fn open_ballots_are_read_while_voting() {
    let world = World::new(Secrecy::Open).await;
    for n in 1..=2 {
        world
            .service
            .cast(&voter(n), ELECTION, ballot(GRACE))
            .await
            .unwrap();
    }
    let page = world
        .service
        .sealed(&voter(1), ELECTION, PageQuery::default())
        .await
        .unwrap();
    let voters: BTreeSet<_> = page.items.iter().filter_map(|b| b.voter_id).collect();
    assert_eq!(voters, world.announced());
}

#[tokio::test]
async fn a_voter_lists_their_own_participations() {
    let world = World::new(Secrecy::Open).await;
    let mut elections = Vec::new();
    for n in 0..3 {
        let id = Uuid::from_u128(0xe1 + n);
        world.change(|e| e.id = id);
        world
            .service
            .cast(&voter(1), id, ballot(ADA))
            .await
            .unwrap();
        elections.push(id);
    }
    world
        .service
        .cast(&voter(2), elections[2], ballot(ADA))
        .await
        .unwrap();
    let query = |cursor| PageQuery {
        limit: Some(2),
        cursor,
    };
    let first = world
        .service
        .participations(&voter(1), query(None))
        .await
        .unwrap();
    let second = world
        .service
        .participations(&voter(1), query(first.next_cursor.clone()))
        .await
        .unwrap();
    assert_eq!((first.items.len(), second.items.len()), (2, 1));
    let mut listed: Vec<Uuid> = first
        .items
        .iter()
        .chain(&second.items)
        .map(|p| p.election_id)
        .collect();
    listed.sort_unstable();
    assert_eq!(listed, elections);
    let bad = world
        .service
        .participations(&voter(1), query(Some("x".to_owned())))
        .await;
    assert!(matches!(bad, Err(CanonicalError::InvalidArgument { .. })));
}

/// Every method asks the PDP for the type and action of docs/arch/authorization.md §4.
#[tokio::test]
async fn every_method_asks_the_pdp() {
    let pdp = RecordingPdp::permitting();
    let world = World::with(Secrecy::Secret, &pdp).await;
    let api = BallotBoxLocalClient::new(Arc::clone(&world.service));
    api.get_ballot_form(voter(1), ELECTION).await.unwrap();
    api.cast_ballot(voter(1), ELECTION, ballot(ADA))
        .await
        .unwrap();
    api.my_participations(voter(1), PageQuery::default())
        .await
        .unwrap();
    api.count_ballots(voter(1), ELECTION).await.unwrap();
    world.change(|e| e.status = ElectionStatus::Closed);
    api.list_sealed_ballots(voter(1), ELECTION, PageQuery::default())
        .await
        .unwrap();
    let expected: Vec<(String, String)> = [
        (gts_id!("vh.votehub.ballot_box.ballot_form.v1~"), "get"),
        (gts_id!("vh.votehub.ballot_box.ballot.v1~"), "cast"),
        (gts_id!("vh.votehub.ballot_box.participation.v1~"), "list"),
        (gts_id!("vh.votehub.ballot_box.sealed_ballot.v1~"), "count"),
        (gts_id!("vh.votehub.ballot_box.sealed_ballot.v1~"), "list"),
    ]
    .into_iter()
    .map(|(r, a)| (r.to_owned(), a.to_owned()))
    .collect();
    assert_eq!(pdp.asked(), expected);
}

#[tokio::test]
async fn a_refusal_of_the_pdp_is_permission_denied() {
    let world = World::with(Secrecy::Open, &RecordingPdp::denying()).await;
    let service = &world.service;
    let query = PageQuery::default;
    for refused in [
        service.form(&voter(1), ELECTION).await.err(),
        service.cast(&voter(1), ELECTION, ballot(ADA)).await.err(),
        service.participations(&voter(1), query()).await.err(),
        service.counts(&voter(1), ELECTION).await.err(),
        service.sealed(&voter(1), ELECTION, query()).await.err(),
    ] {
        assert!(
            matches!(refused, Some(CanonicalError::PermissionDenied { .. })),
            "{refused:?}"
        );
    }
    assert!(world.announced().is_empty());
}
