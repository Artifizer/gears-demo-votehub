//! Counting from events, comparing with Ballot Box, repairing and announcing.

use toolkit_security::AccessScope;
use uuid::Uuid;
use vh_elections_sdk::models::{ElectionStatus, Quorum, QuorumKind, ResultsVisibility, Secrecy};

use super::super::ports::{Change, Notice, Phase, Recorder, ResultsStore, StoreError};
use super::super::tally::quorum_votes;
use super::super::test_support::{
    ADA, ELECTION, GRACE, World, chair_counts, happened, noon, seconds,
};
use super::Fact;

#[tokio::test]
async fn an_event_is_counted_once() {
    let world = World::new(Secrecy::Open).await;
    let first = world.cast(ADA, 4, noon());
    world.apply(&first).await;
    world.apply(&first).await;
    world.apply(&world.cast(GRACE, 5, noon())).await;
    world.apply(&first).await;

    let figures = world.figures().await;
    assert_eq!(figures.participated, 2);
    assert_eq!(chair_counts(&figures.tallies[0].outcome), [1, 1]);
    assert_eq!(figures.tallies[1].outcome["total"], 2);
    let history = world.store.history(&figures).await.unwrap();
    assert_eq!(history.len(), 1);
    assert_eq!(history[0].accepted, 2);
}

#[tokio::test]
async fn a_secret_ballot_has_no_tally_before_the_totals_are_compared() {
    let world = World::new(Secrecy::Secret).await;
    for _ in 0..3 {
        world.apply(&world.cast(ADA, 4, noon())).await;
    }
    let figures = world.figures().await;
    assert_eq!(figures.participated, 3);
    assert_eq!(chair_counts(&figures.tallies[0].outcome), [0, 0]);

    world.close(noon()).await;
    world.engine.run_due(noon() + seconds(2)).await.unwrap();
    let figures = world.figures().await;
    assert_eq!(chair_counts(&figures.tallies[0].outcome), [3, 0]);
    assert!(figures.reconciled.unwrap().matched);
}

#[tokio::test]
async fn an_event_of_an_unknown_election_is_passed_over() {
    let world = World::new(Secrecy::Open).await;
    let mut event = happened(Fact::Opened, noon());
    event.election_id = Uuid::from_u128(0xbad);
    assert!(!world.engine.apply(&world.store, &event).await.unwrap());
}

#[tokio::test]
async fn a_write_from_an_old_revision_changes_nothing() {
    let world = World::new(Secrecy::Open).await;
    world.apply(&happened(Fact::Opened, noon())).await;
    let old = world.figures().await;
    world.apply(&world.cast(ADA, 4, noon())).await;
    let written = world.store.record(Change::of(old)).await;
    assert!(matches!(written, Err(StoreError::Changed)), "{written:?}");
    assert_eq!(world.figures().await.participated, 1);
}

#[tokio::test]
async fn concurrent_events_are_all_counted() {
    let world = World::new(Secrecy::Open).await;
    world.apply(&happened(Fact::Opened, noon())).await;
    let events: Vec<_> = (0..4).map(|_| world.cast(ADA, 3, noon())).collect();
    tokio::join!(
        world.apply(&events[0]),
        world.apply(&events[1]),
        world.apply(&events[2]),
        world.apply(&events[3]),
    );
    let figures = world.figures().await;
    assert_eq!(figures.participated, 4);
    assert_eq!(chair_counts(&figures.tallies[0].outcome), [4, 0]);
}

#[tokio::test]
async fn matching_totals_are_announced_once() {
    let world = World::new(Secrecy::Open).await;
    world.apply(&world.cast(ADA, 4, noon())).await;
    world.close(noon()).await;
    // A ballot accepted at the last moment may still be on its way to the database.
    world.engine.run_due(noon()).await.unwrap();
    assert_eq!(world.figures().await.reconciled, None);

    for later in [2, 3, 60] {
        let now = noon() + seconds(later);
        world.engine.run_due(now).await.unwrap();
        world.engine.sweep(now).await.unwrap();
    }
    let totals = world.figures().await.reconciled.unwrap();
    assert!(totals.matched);
    assert_eq!(
        (totals.participations, totals.ballots, totals.counted),
        (1, 1, 1)
    );
    assert_eq!(world.events.take(), [Notice::Reconciled]);
}

#[tokio::test]
async fn late_events_are_waited_for_and_then_the_stored_ballots_decide() {
    let world = World::new(Secrecy::Open).await;
    world.apply(&world.cast(ADA, 4, noon())).await;
    let lost = world.cast(GRACE, 2, noon());
    world.close(noon()).await;
    world.engine.run_due(noon() + seconds(5)).await.unwrap();
    assert_eq!(world.figures().await.reconciled, None);

    world.engine.run_due(noon() + seconds(11)).await.unwrap();
    let figures = world.figures().await;
    assert!(figures.reconciled.unwrap().matched);
    assert_eq!(figures.participated, 2);
    assert_eq!(chair_counts(&figures.tallies[0].outcome), [1, 1]);

    // The event arrives after all: the ballots are compared again, not counted twice.
    world.apply(&lost).await;
    world.engine.run_due(noon() + seconds(12)).await.unwrap();
    let figures = world.figures().await;
    assert!(figures.reconciled.unwrap().matched);
    assert_eq!(figures.participated, 2);
    assert_eq!(chair_counts(&figures.tallies[0].outcome), [1, 1]);
}

#[tokio::test]
async fn a_lost_ballot_is_a_mismatch_until_it_is_found() {
    let world = World::new(Secrecy::Secret).await;
    world.apply(&world.cast(ADA, 4, noon())).await;
    *world.ballots.lost.lock().unwrap() = 1;
    world.close(noon()).await;
    world.engine.run_due(noon() + seconds(2)).await.unwrap();
    world.engine.sweep(noon() + seconds(3)).await.unwrap();
    assert!(!world.figures().await.reconciled.unwrap().matched);
    assert_eq!(world.events.take(), [Notice::Reconciled]);

    *world.ballots.lost.lock().unwrap() = 0;
    world.engine.sweep(noon() + seconds(4)).await.unwrap();
    assert!(world.figures().await.reconciled.unwrap().matched);
    assert_eq!(world.events.take(), [Notice::Reconciled]);
}

#[tokio::test]
async fn the_sweep_finds_what_no_event_told() {
    let world = World::new(Secrecy::Open).await;
    world.cast(ADA, 4, noon());
    world.engine.sweep(noon() + seconds(1)).await.unwrap();
    world.engine.sweep(noon() + seconds(30)).await.unwrap();
    let figures = world.figures().await;
    assert_eq!((figures.phase, figures.participated), (Phase::Open, 1));
    assert_eq!(chair_counts(&figures.tallies[0].outcome), [1, 0]);
    assert_eq!(world.store.history(&figures).await.unwrap()[0].accepted, 1);

    world.change(|election| election.status = ElectionStatus::Closed);
    world.engine.sweep(noon() + seconds(40)).await.unwrap();
    world.engine.run_due(noon() + seconds(42)).await.unwrap();
    assert!(world.figures().await.reconciled.unwrap().matched);

    world.change(|election| election.status = ElectionStatus::Released);
    world.engine.sweep(noon() + seconds(50)).await.unwrap();
    assert_eq!(world.figures().await.phase, Phase::Released);
}

#[tokio::test]
async fn every_voter_hears_of_the_release_once() {
    let world = World::new(Secrecy::Open).await;
    world.close(noon()).await;
    world.engine.run_due(noon() + seconds(2)).await.unwrap();
    world.release(noon() + seconds(3)).await;
    world.events.take();
    world.engine.run_due(noon() + seconds(4)).await.unwrap();
    world.engine.run_due(noon() + seconds(5)).await.unwrap();
    let told: Vec<_> = (1..=5)
        .map(|n| Notice::ReleasedTo(Uuid::from_u128(n)))
        .collect();
    assert_eq!(world.events.take(), told);
    assert!(world.figures().await.announced);
}

#[tokio::test]
async fn live_figures_are_published_merged() {
    let world = World::new(Secrecy::Open).await;
    world.change(|election| election.results_visibility = ResultsVisibility::Live);
    world.apply(&world.cast(ADA, 4, noon())).await;
    world.apply(&world.cast(ADA, 4, noon())).await;
    world.engine.publish().await.unwrap();
    world.engine.publish().await.unwrap();
    assert_eq!(
        world.events.take(),
        [Notice::Turnout, Notice::Tally, Notice::PublicTally]
    );
}

/// VH-LIVE-004.
#[tokio::test]
async fn a_secret_election_publishes_turnout_only() {
    let world = World::new(Secrecy::Secret).await;
    world.change(|election| election.results_visibility = ResultsVisibility::Live);
    world.apply(&world.cast(ADA, 4, noon())).await;
    world.engine.publish().await.unwrap();
    world.close(noon()).await;
    world.engine.run_due(noon() + seconds(2)).await.unwrap();
    world.engine.publish().await.unwrap();
    assert_eq!(
        world.events.take(),
        [Notice::Turnout, Notice::Reconciled, Notice::Turnout]
    );
}

#[tokio::test]
async fn applied_events_are_forgotten_after_a_month() {
    let world = World::new(Secrecy::Open).await;
    let event = world.cast(ADA, 4, noon());
    world.apply(&event).await;
    world.store.forget_events(noon()).await.unwrap();
    world.apply(&event).await;
    assert_eq!(world.figures().await.participated, 1);
    let later = chrono::Utc::now() + seconds(1);
    world.store.forget_events(later).await.unwrap();
    world.apply(&event).await;
    assert_eq!(world.figures().await.participated, 2);
}

#[tokio::test]
async fn another_tenant_sees_no_figures() {
    let world = World::new(Secrecy::Open).await;
    world.apply(&happened(Fact::Opened, noon())).await;
    let foreign = AccessScope::for_tenant(Uuid::from_u128(0xbad));
    assert_eq!(world.store.find(&foreign, ELECTION).await.unwrap(), None);
    assert_eq!(world.store.page(&foreign, None, 9).await.unwrap(), []);
    assert_eq!(world.store.totals(&foreign).await.unwrap().open, 0);
}

#[test]
fn a_quorum_is_rounded_up() {
    let quorum = |kind, value| Quorum { kind, value };
    assert_eq!(quorum_votes(quorum(QuorumKind::None, None), 5), 0);
    assert_eq!(quorum_votes(quorum(QuorumKind::Percent, Some(50)), 5), 3);
    assert_eq!(quorum_votes(quorum(QuorumKind::Percent, Some(40)), 5), 2);
    assert_eq!(quorum_votes(quorum(QuorumKind::Count, Some(4)), 5), 4);
}
