//! Elections follow the clock, and limits follow the plan upwards.

use chrono::Duration;
use toolkit_canonical_errors::CanonicalError;
use vh_elections_sdk::gts::actions;
use vh_elections_sdk::models::{ElectionPatch, ElectionStatus};
use vh_gear_support::testing::user_context;

use crate::domain::ports::{Notice, Work};
use crate::domain::test_support::{EMPTY, Interruption, World, council, now};

#[tokio::test]
async fn a_scheduled_election_opens_and_closes_at_its_times() {
    let world = World::new().await;
    let (api, ctx) = (&world.service, user_context());
    let id = api.create(&ctx, council()).await.unwrap().id;
    let election = api.transition(&ctx, id, actions::SCHEDULE).await.unwrap();

    api.run_due(election.opens_at - Duration::seconds(1))
        .await
        .unwrap();
    assert_eq!(
        api.get(&ctx, id).await.unwrap().status,
        ElectionStatus::Scheduled
    );

    api.run_due(election.opens_at).await.unwrap();
    api.run_due(election.opens_at).await.unwrap();
    let open = api.get(&ctx, id).await.unwrap();
    assert_eq!(
        (open.status, open.eligible_count),
        (ElectionStatus::Open, Some(2))
    );
    assert_eq!(open.opens_at, election.opens_at);

    api.run_due(election.closes_at).await.unwrap();
    let closed = api.get(&ctx, id).await.unwrap();
    assert_eq!((closed.status, world.units()), (ElectionStatus::Closed, 0));
    let opened = world
        .notices(id)
        .into_iter()
        .filter(|n| *n == Notice::Opened);
    assert_eq!(opened.count(), 1);
}

#[tokio::test]
async fn an_election_missed_while_the_server_was_down_opens_and_closes() {
    let world = World::new().await;
    let (api, ctx) = (&world.service, user_context());
    let mut nobody = council();
    nobody.eligible_groups[0].group_id = EMPTY;
    let id = api.create(&ctx, nobody).await.unwrap().id;
    let election = api.transition(&ctx, id, actions::SCHEDULE).await.unwrap();
    api.run_due(election.closes_at + Duration::days(1))
        .await
        .unwrap();
    let closed = api.get(&ctx, id).await.unwrap();
    assert_eq!(
        (closed.status, closed.eligible_count),
        (ElectionStatus::Closed, Some(0))
    );
}

#[tokio::test]
async fn a_unit_left_behind_is_returned() {
    let world = World::new().await;
    let (api, ctx) = (&world.service, user_context());
    let id = api.create(&ctx, council()).await.unwrap().id;
    // The server stops after the unit is taken: the event outbox refuses the transition.
    *world.events.down.lock().unwrap() = true;
    assert!(api.transition(&ctx, id, actions::OPEN).await.is_err());
    assert_eq!(world.units(), 1);
    api.run_due(now()).await.unwrap();
    assert_eq!(world.units(), 1, "the transition may still be running");
    api.run_due(now() + Duration::minutes(2)).await.unwrap();
    assert_eq!(world.units(), 0);
}

#[tokio::test]
async fn an_upgrade_raises_the_voter_limit_and_a_downgrade_keeps_it() {
    let world = World::new().await;
    let (api, ctx) = (&world.service, user_context());
    let id = api.create(&ctx, council()).await.unwrap().id;
    api.transition(&ctx, id, actions::SCHEDULE).await.unwrap();
    for (plan, expected) in [(500, 500), (25, 500)] {
        world.platform.limits.lock().unwrap().voters_per_election = plan;
        api.refresh_limits(now()).await.unwrap();
        assert_eq!(api.get(&ctx, id).await.unwrap().voter_limit, Some(expected));
    }
}

#[tokio::test]
async fn an_election_extended_before_its_turn_stays_open() {
    let world = World::new().await;
    let (api, ctx) = (&world.service, user_context());
    let id = api.create(&ctx, council()).await.unwrap().id;
    let election = api.transition(&ctx, id, actions::OPEN).await.unwrap();
    // The scheduler found it due, then a manager moved the end.
    let patch = ElectionPatch {
        closes_at: Some(election.closes_at + Duration::days(1)),
        ..ElectionPatch::default()
    };
    api.update(&ctx, id, patch).await.unwrap();
    let due = election.closes_at;
    api.handle(Work::Close(due), id, due).await.unwrap();
    assert_eq!(
        api.get(&ctx, id).await.unwrap().status,
        ElectionStatus::Open
    );
}

#[tokio::test]
async fn a_unit_taken_for_an_election_that_ended_meanwhile_is_returned() {
    let world = World::new().await;
    let (api, ctx) = (&world.service, user_context());
    let id = api.create(&ctx, council()).await.unwrap().id;
    api.transition(&ctx, id, actions::OPEN).await.unwrap();
    api.return_stray_unit(id).await.unwrap();
    assert_eq!(world.units(), 1, "an open election keeps its unit");

    // Closed while the unit is being taken again.
    *world.platform.on_take.lock().unwrap() = Some(Interruption::Close(id));
    world.interrupt();
    api.refresh_limits(now()).await.unwrap();
    assert_eq!(world.units(), 0);
}

#[tokio::test]
async fn a_draft_deleted_while_it_is_scheduled_leaves_no_unit() {
    let world = World::new().await;
    let (api, ctx) = (&world.service, user_context());
    let id = api.create(&ctx, council()).await.unwrap().id;
    *world.platform.on_take.lock().unwrap() = Some(Interruption::Delete(id));
    world.interrupt();
    let result = api.transition(&ctx, id, actions::SCHEDULE).await;
    assert!(
        matches!(result, Err(CanonicalError::Aborted { .. })),
        "{result:?}"
    );
    assert_eq!(world.units(), 0);
}
