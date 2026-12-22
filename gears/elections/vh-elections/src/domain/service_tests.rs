//! The operations of the contract, on a real database: what the PDP is asked, the state
//! machine, the licence, the snapshot and what voters see.

use chrono::Duration;
use toolkit_canonical_errors::CanonicalError;
use toolkit_gts::gts_id;
use toolkit_security::SecurityContext;
use uuid::Uuid;
use vh_elections_sdk::ElectionsApi;
use vh_elections_sdk::gts::actions;
use vh_elections_sdk::models::{
    ElectionKind, ElectionPatch, ElectionStatus, EligibilityQuery, EligibleGroup, ListQuery,
    Secrecy,
};
use vh_gear_support::testing::{RecordingPdp, user_context};

use crate::contract::ElectionsLocalClient;
use crate::domain::ports::{Notice, Outcome, Totals};
use crate::domain::test_support::{
    CALLER, COLLECTION, EMPTY, OTHER_VOTER, STUDENTS, World, council, now,
};

const ELECTION: &str = gts_id!("vh.votehub.elections.election.v1~");
const ELIGIBILITY: &str = gts_id!("vh.votehub.elections.eligibility.v1~");

/// A user of the same tenant who is in no snapshot.
fn stranger() -> SecurityContext {
    SecurityContext::builder()
        .subject_id(Uuid::from_u128(99))
        .subject_tenant_id(user_context().subject_tenant_id())
        .build()
        .unwrap()
}

fn precondition<T: std::fmt::Debug>(result: Result<T, CanonicalError>, about: &str) {
    match result {
        Err(err @ CanonicalError::FailedPrecondition { .. }) => {
            assert!(format!("{err:?}").contains(about), "{about}: {err:?}");
        }
        other => panic!("{about}: {other:?}"),
    }
}

#[tokio::test]
async fn every_method_asks_the_pdp() {
    let pdp = RecordingPdp::permitting();
    let api = ElectionsLocalClient::new(World::with(&pdp).await.service);
    let ctx = user_context;
    let id = Uuid::from_u128(7);
    let members = EligibilityQuery {
        members: Some(true),
        ..EligibilityQuery::default()
    };
    api.create_election(ctx(), council()).await.unwrap();
    api.list_elections(ctx(), ListQuery::default())
        .await
        .unwrap();
    api.my_elections(ctx(), ListQuery::default()).await.unwrap();
    for missing in [
        api.get_election(ctx(), id).await.err(),
        api.update_election(ctx(), id, ElectionPatch::default())
            .await
            .err(),
        api.delete_election(ctx(), id).await.err(),
        api.schedule_election(ctx(), id).await.err(),
        api.unschedule_election(ctx(), id).await.err(),
        api.open_election(ctx(), id).await.err(),
        api.close_election(ctx(), id).await.err(),
        api.release_election(ctx(), id).await.err(),
        api.get_eligibility(ctx(), id, EligibilityQuery::default())
            .await
            .err(),
        api.get_eligibility(ctx(), id, members).await.err(),
        api.get_for_voting(ctx(), id).await.err(),
        api.is_in_snapshot(ctx(), id, CALLER).await.err(),
    ] {
        assert!(
            matches!(missing, Some(CanonicalError::NotFound { .. })),
            "{missing:?}"
        );
    }
    let expected: Vec<(String, String)> = [
        (ELECTION, "create"),
        (ELECTION, "list"),
        (ELECTION, "list_eligible"),
        (ELECTION, "get"),
        (ELECTION, "update"),
        (ELECTION, "delete"),
        (ELECTION, "schedule"),
        (ELECTION, "unschedule"),
        (ELECTION, "open"),
        (ELECTION, "close"),
        (ELECTION, "release"),
        (ELIGIBILITY, "get"),
        (ELIGIBILITY, "list"),
        (ELIGIBILITY, "get"),
        (ELECTION, "get_eligible"),
        (ELECTION, "get_eligible"),
    ]
    .into_iter()
    .map(|(r, a)| (r.to_owned(), a.to_owned()))
    .collect();
    assert_eq!(pdp.asked(), expected);
}

#[tokio::test]
async fn a_refusal_is_permission_denied() {
    let world = World::with(&RecordingPdp::denying()).await;
    for refused in [
        world
            .service
            .get(&user_context(), Uuid::from_u128(7))
            .await
            .err(),
        world.service.create(&user_context(), council()).await.err(),
    ] {
        assert!(
            matches!(refused, Some(CanonicalError::PermissionDenied { .. })),
            "{refused:?}"
        );
    }
}

#[tokio::test]
async fn a_draft_is_stored_changed_and_deleted() {
    let world = World::new().await;
    let (api, ctx) = (&world.service, user_context());
    let mut new = council();
    new.collection_group_id = Some(COLLECTION);
    let draft = api.create(&ctx, new).await.unwrap();
    assert_eq!(draft.owner_tenant_id, ctx.subject_tenant_id());
    assert_eq!(api.get(&ctx, draft.id).await.unwrap(), draft);

    let patch = ElectionPatch {
        title: Some("Board".to_owned()),
        questions: Some(Vec::new()),
        eligible_groups: Some(vec![EligibleGroup {
            group_id: EMPTY,
            include_subgroups: false,
        }]),
        ..ElectionPatch::default()
    };
    let changed = api.update(&ctx, draft.id, patch).await.unwrap();
    assert_eq!(
        (changed.title.as_str(), changed.questions.len()),
        ("Board", 0)
    );
    assert_eq!(api.get(&ctx, draft.id).await.unwrap(), changed);

    let foreign = ElectionPatch {
        eligible_groups: Some(vec![EligibleGroup {
            group_id: Uuid::from_u128(404),
            include_subgroups: false,
        }]),
        ..ElectionPatch::default()
    };
    let refused = api.update(&ctx, draft.id, foreign).await;
    assert!(
        matches!(refused, Err(CanonicalError::InvalidArgument { .. })),
        "{refused:?}"
    );

    api.delete(&ctx, draft.id).await.unwrap();
    let gone = api.get(&ctx, draft.id).await;
    assert!(
        matches!(gone, Err(CanonicalError::NotFound { .. })),
        "{gone:?}"
    );
}

#[tokio::test]
async fn an_election_goes_from_draft_to_closed() {
    let world = World::new().await;
    let (api, ctx) = (&world.service, user_context());
    let id = api.create(&ctx, council()).await.unwrap().id;
    precondition(
        api.transition(&ctx, id, actions::CLOSE).await,
        "WRONG_STATUS",
    );
    precondition(
        api.transition(&ctx, id, actions::UNSCHEDULE).await,
        "WRONG_STATUS",
    );

    let scheduled = api.transition(&ctx, id, actions::SCHEDULE).await.unwrap();
    assert_eq!(scheduled.status, ElectionStatus::Scheduled);
    assert_eq!((scheduled.voter_limit, world.units()), (Some(100), 1));
    precondition(api.delete(&ctx, id).await, "WRONG_STATUS");
    precondition(
        api.transition(&ctx, id, actions::SCHEDULE).await,
        "WRONG_STATUS",
    );

    let draft = api.transition(&ctx, id, actions::UNSCHEDULE).await.unwrap();
    assert_eq!((draft.status, world.units()), (ElectionStatus::Draft, 0));

    let open = api.transition(&ctx, id, actions::OPEN).await.unwrap();
    assert_eq!(
        (open.status, open.eligible_count),
        (ElectionStatus::Open, Some(2))
    );
    assert!(open.opens_at <= now(), "opening early moves the window");
    assert_eq!(world.units(), 1);
    assert_eq!(api.get(&ctx, id).await.unwrap(), open);
    precondition(
        api.transition(&ctx, id, actions::RELEASE).await,
        "WRONG_STATUS",
    );

    let closed = api.transition(&ctx, id, actions::CLOSE).await.unwrap();
    assert_eq!((closed.status, world.units()), (ElectionStatus::Closed, 0));
    assert!(closed.closes_at <= now());
    precondition(
        api.transition(&ctx, id, actions::RELEASE).await,
        "NOT_RECONCILED",
    );
    let late = api.update(&ctx, id, ElectionPatch::default()).await;
    precondition(late, "WRONG_STATUS");

    assert_eq!(
        world.notices(id),
        [
            Notice::Scheduled,
            Notice::Unscheduled,
            Notice::Opened,
            Notice::Invited(CALLER),
            Notice::Invited(OTHER_VOTER),
            Notice::Closed,
        ]
    );
}

#[tokio::test]
async fn an_incomplete_or_audienceless_election_does_not_start() {
    let world = World::new().await;
    let (api, ctx) = (&world.service, user_context());
    let mut incomplete = council();
    incomplete.questions.clear();
    let id = api.create(&ctx, incomplete).await.unwrap().id;
    precondition(
        api.transition(&ctx, id, actions::SCHEDULE).await,
        "questions",
    );

    let mut nobody = council();
    nobody.eligible_groups[0].group_id = EMPTY;
    let id = api.create(&ctx, nobody).await.unwrap().id;
    precondition(
        api.transition(&ctx, id, actions::OPEN).await,
        "NO_ELIGIBLE_VOTERS",
    );
    assert_eq!(world.units(), 0);
}

#[tokio::test]
async fn the_plan_limits_active_elections_and_secret_ballots() {
    let world = World::new().await;
    let (api, ctx) = (&world.service, user_context());
    let mut secret = council();
    secret.secrecy = Secrecy::Secret;
    let secret = api.create(&ctx, secret).await.unwrap().id;
    let refused = api.transition(&ctx, secret, actions::SCHEDULE).await;
    precondition(refused, "SECRET_BALLOTS_NOT_LICENSED");

    let first = api.create(&ctx, council()).await.unwrap().id;
    let second = api.create(&ctx, council()).await.unwrap().id;
    api.transition(&ctx, first, actions::SCHEDULE)
        .await
        .unwrap();
    let refused = api.transition(&ctx, second, actions::OPEN).await;
    assert!(
        matches!(refused, Err(CanonicalError::ResourceExhausted { .. })),
        "{refused:?}"
    );
    assert_eq!(
        api.get(&ctx, second).await.unwrap().status,
        ElectionStatus::Draft
    );
    assert_eq!(world.notices(second), []);

    world.platform.limits.lock().unwrap().secret_ballots = true;
    api.transition(&ctx, first, actions::UNSCHEDULE)
        .await
        .unwrap();
    api.transition(&ctx, secret, actions::SCHEDULE)
        .await
        .unwrap();
}

#[tokio::test]
async fn the_kind_of_a_draft_can_change_until_it_is_scheduled() {
    let world = World::new().await;
    let (api, ctx) = (&world.service, user_context());
    let id = api.create(&ctx, council()).await.unwrap().id;
    let to = |kind| ElectionPatch {
        kind: Some(kind),
        ..ElectionPatch::default()
    };
    api.update(&ctx, id, to(ElectionKind::Survey))
        .await
        .unwrap();
    assert_eq!(
        api.get(&ctx, id).await.unwrap().kind,
        ElectionKind::Survey,
        "it is stored"
    );
    api.transition(&ctx, id, actions::OPEN).await.unwrap();
    let refused = api.update(&ctx, id, to(ElectionKind::Poll)).await;
    precondition(refused, "kind");
    let form = api.for_voting(&ctx, id).await.unwrap();
    assert_eq!(form.kind, ElectionKind::Survey);
}

#[test]
fn a_new_election_without_a_kind_is_an_election() {
    let mut new = serde_json::to_value(council()).unwrap();
    new.as_object_mut().unwrap().remove("kind");
    let new: vh_elections_sdk::models::NewElection = serde_json::from_value(new).unwrap();
    assert_eq!(new.kind, ElectionKind::Election);
}

#[tokio::test]
async fn an_open_election_can_be_renamed_and_extended_only() {
    let world = World::new().await;
    let (api, ctx) = (&world.service, user_context());
    let id = api.create(&ctx, council()).await.unwrap().id;
    let open = api.transition(&ctx, id, actions::OPEN).await.unwrap();
    let later = open.closes_at + Duration::days(1);
    let extend = |closes_at| ElectionPatch {
        title: Some("Council".to_owned()),
        closes_at: Some(closes_at),
        ..ElectionPatch::default()
    };
    let extended = api.update(&ctx, id, extend(later)).await.unwrap();
    assert_eq!(extended.closes_at, later);
    let read = api.get(&ctx, id).await.unwrap();
    assert_eq!(
        (read.title.as_str(), read.questions),
        ("Council", open.questions)
    );

    let past = api
        .update(&ctx, id, extend(now() - Duration::hours(1)))
        .await;
    assert!(
        matches!(past, Err(CanonicalError::InvalidArgument { .. })),
        "{past:?}"
    );
    let frozen = ElectionPatch {
        questions: Some(Vec::new()),
        ..ElectionPatch::default()
    };
    precondition(api.update(&ctx, id, frozen).await, "FROZEN");
}

#[tokio::test]
async fn nothing_changes_while_events_cannot_be_recorded() {
    let world = World::new().await;
    let (api, ctx) = (&world.service, user_context());
    let id = api.create(&ctx, council()).await.unwrap().id;
    *world.events.down.lock().unwrap() = true;
    let refused = api.transition(&ctx, id, actions::OPEN).await;
    assert!(
        matches!(refused, Err(CanonicalError::ServiceUnavailable { .. })),
        "{refused:?}"
    );
    let draft = api.get(&ctx, id).await.unwrap();
    assert_eq!(
        (draft.status, draft.eligible_count),
        (ElectionStatus::Draft, None)
    );
}

#[tokio::test]
async fn eligibility_is_counted_before_and_frozen_after_opening() {
    let world = World::new().await;
    let (api, ctx) = (&world.service, user_context());
    let id = api.create(&ctx, council()).await.unwrap().id;
    let one = |cursor| EligibilityQuery {
        members: Some(true),
        limit: Some(1),
        cursor,
    };
    for frozen in [false, true] {
        if frozen {
            api.transition(&ctx, id, actions::OPEN).await.unwrap();
        }
        let count = api
            .eligibility(&ctx, id, EligibilityQuery::default())
            .await
            .unwrap();
        assert_eq!((count.frozen, count.eligible_count), (frozen, 2));
        assert!(count.voters.is_empty());
        let first = api.eligibility(&ctx, id, one(None)).await.unwrap();
        assert_eq!(first.voters, [CALLER]);
        let second = api
            .eligibility(&ctx, id, one(first.next_cursor))
            .await
            .unwrap();
        assert_eq!(
            (second.voters, second.next_cursor),
            (vec![OTHER_VOTER], None)
        );
    }
    let bad = api.eligibility(&ctx, id, one(Some("x".to_owned()))).await;
    assert!(matches!(bad, Err(CanonicalError::InvalidArgument { .. })));
}

#[tokio::test]
async fn voters_see_their_elections_once_these_open() {
    let world = World::new().await;
    let (api, ctx) = (&world.service, user_context());
    let id = api.create(&ctx, council()).await.unwrap().id;
    let hidden = api.for_voting(&ctx, id).await;
    assert!(
        matches!(hidden, Err(CanonicalError::NotFound { .. })),
        "{hidden:?}"
    );
    assert_eq!(
        api.mine(&ctx, ListQuery::default()).await.unwrap().items,
        []
    );

    api.transition(&ctx, id, actions::OPEN).await.unwrap();
    let mine = api.mine(&ctx, ListQuery::default()).await.unwrap().items;
    assert_eq!(mine.iter().map(|e| e.id).collect::<Vec<_>>(), [id]);
    let view = api.for_voting(&ctx, id).await.unwrap();
    assert_eq!((view.voter_limit, view.questions.len()), (Some(100), 1));
    assert!(api.in_snapshot(&ctx, id, CALLER).await.unwrap().eligible);
    let other = api.in_snapshot(&ctx, id, OTHER_VOTER).await;
    assert!(matches!(
        other,
        Err(CanonicalError::PermissionDenied { .. })
    ));

    let stranger = stranger();
    assert_eq!(
        api.mine(&stranger, ListQuery::default())
            .await
            .unwrap()
            .items,
        []
    );
    let refused = api.for_voting(&stranger, id).await;
    assert!(
        matches!(refused, Err(CanonicalError::PermissionDenied { .. })),
        "{refused:?}"
    );
    let own = api
        .in_snapshot(&stranger, id, stranger.subject_id())
        .await
        .unwrap();
    assert!(!own.eligible);
    assert_eq!(STUDENTS, council().eligible_groups[0].group_id);
}

#[tokio::test]
async fn results_are_released_once_every_ballot_is_counted() {
    let world = World::new().await;
    let (api, ctx) = (&world.service, user_context());
    let id = api.create(&ctx, council()).await.unwrap().id;
    api.transition(&ctx, id, actions::OPEN).await.unwrap();
    api.transition(&ctx, id, actions::CLOSE).await.unwrap();
    precondition(
        api.transition(&ctx, id, actions::RELEASE).await,
        "NOT_RECONCILED",
    );
    *world.results.0.lock().unwrap() = Outcome::Mismatched;
    precondition(
        api.transition(&ctx, id, actions::RELEASE).await,
        "RESULTS_MISMATCH",
    );
    let totals = Totals {
        accepted: 1,
        eligible: 2,
        quorum_met: true,
    };
    *world.results.0.lock().unwrap() = Outcome::Matched(totals);
    let released = api.transition(&ctx, id, actions::RELEASE).await.unwrap();
    assert_eq!(released.status, ElectionStatus::Released);
    assert_eq!(released.released_by, Some(CALLER));
    assert!(released.released_at.is_some_and(|at| at <= now()));
    assert_eq!(api.get(&ctx, id).await.unwrap(), released);
    assert_eq!(world.notices(id).last(), Some(&Notice::Released(totals)));
    precondition(
        api.transition(&ctx, id, actions::RELEASE).await,
        "WRONG_STATUS",
    );
}

#[tokio::test]
async fn an_election_is_a_member_of_its_collection_while_it_exists() {
    let world = World::new().await;
    let (api, ctx) = (&world.service, user_context());
    let mut new = council();
    new.collection_group_id = Some(COLLECTION);
    let id = api.create(&ctx, new).await.unwrap().id;
    let members = || world.platform.members.lock().unwrap().clone();
    assert!(members().contains(&(COLLECTION, id)));
    api.delete(&ctx, id).await.unwrap();
    assert!(members().is_empty());
}
