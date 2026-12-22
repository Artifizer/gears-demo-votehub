//! Who sees which figures when, and what every method asks the PDP
//! (docs/arch/authorization.md §4).

use chrono::{TimeDelta, Utc};
use toolkit_canonical_errors::CanonicalError;
use toolkit_gts::gts_id;
use uuid::Uuid;
use vh_elections_sdk::models::{ElectionStatus, ResultsVisibility, Secrecy};
use vh_gear_support::testing::RecordingPdp;
use vh_results_sdk::models::{
    ExportFormat, NewExport, PageQuery, ReconciliationStatus, ResultsStage,
};

use super::super::engine::Fact;
use super::super::test_support::{
    ADA, ELECTION, GRACE, World, chair_counts, happened, noon, seconds, user, voter_enforcer,
};

const CSV: NewExport = NewExport {
    format: ExportFormat::Csv,
};

/// An election with `ballots` ballots for Ada, closed and reconciled.
async fn reconciled(secrecy: Secrecy, ballots: usize) -> World {
    let world = World::new(secrecy).await;
    world.apply(&happened(Fact::Opened, noon())).await;
    for _ in 0..ballots {
        world.apply(&world.cast(ADA, 4, noon())).await;
    }
    world.close(noon()).await;
    world.engine.run_due(noon() + seconds(2)).await.unwrap();
    world
}

fn is_denied<T>(result: &Result<T, CanonicalError>, reason: &str) -> bool {
    matches!(result, Err(err @ CanonicalError::PermissionDenied { .. })
        if format!("{err:?}").contains(reason))
}

#[tokio::test]
async fn every_method_asks_the_pdp() {
    let world = World::new(Secrecy::Open).await;
    world.apply(&happened(Fact::Opened, noon())).await;
    let pdp = RecordingPdp::permitting();
    let service = world.service(pdp.enforcer());
    let caller = user(1);
    service.live_state(&caller, ELECTION).await.unwrap();
    service.turnout(&caller, ELECTION).await.unwrap();
    service
        .turnouts(&caller, PageQuery::default())
        .await
        .unwrap();
    service.results(&caller, ELECTION).await.unwrap();
    service.overview(&caller).await.unwrap();
    assert!(matches!(
        service.export(&caller, ELECTION, CSV).await,
        Err(CanonicalError::FailedPrecondition { .. })
    ));
    let expected = [
        (gts_id!("vh.votehub.results.turnout.v1~"), "get"),
        (gts_id!("vh.votehub.results.turnout.v1~"), "get"),
        (gts_id!("vh.votehub.results.turnout.v1~"), "get"),
        (gts_id!("vh.votehub.results.result.v1~"), "get_unreleased"),
        (gts_id!("vh.votehub.results.overview.v1~"), "get"),
        (gts_id!("vh.votehub.results.export.v1~"), "create"),
    ]
    .map(|(resource, action)| (resource.to_owned(), action.to_owned()));
    assert_eq!(pdp.asked(), expected);
}

#[tokio::test]
async fn a_refusal_is_permission_denied() {
    let world = reconciled(Secrecy::Open, 1).await;
    let service = world.service(RecordingPdp::denying().enforcer());
    assert!(is_denied(&service.overview(&user(1)).await, ""));
    assert!(is_denied(&service.results(&user(1), ELECTION).await, ""));
    assert!(is_denied(&service.turnout(&user(1), ELECTION).await, ""));
}

#[tokio::test]
async fn staff_follow_an_open_ballot_and_see_the_totals_after_it() {
    let world = World::new(Secrecy::Open).await;
    let service = world.service(RecordingPdp::permitting().enforcer());
    world.apply(&world.cast(ADA, 4, noon())).await;
    world.apply(&world.cast(GRACE, 5, noon())).await;

    let live = service.live_state(&user(1), ELECTION).await.unwrap();
    assert_eq!((live.turnout.participated, live.turnout.eligible), (2, 5));
    assert!((live.turnout.percent - 40.0).abs() < 1e-9);
    assert_eq!(chair_counts(&live.tallies[0].outcome), [1, 1]);
    assert_eq!(live.history[0].accepted, 2);

    let results = service.results(&user(1), ELECTION).await.unwrap();
    assert_eq!(results.stage, ResultsStage::Provisional);
    assert_eq!(results.reconciliation, None);
    assert!(!results.quorum_met);

    world.close(noon()).await;
    let pending = service.results(&user(1), ELECTION).await.unwrap();
    assert_eq!(
        pending.reconciliation.unwrap().status,
        ReconciliationStatus::Pending
    );
    world.engine.run_due(noon() + seconds(2)).await.unwrap();
    let results = service.results(&user(1), ELECTION).await.unwrap();
    assert_eq!(results.stage, ResultsStage::Reconciled);
    let totals = results.reconciliation.unwrap();
    assert_eq!(totals.status, ReconciliationStatus::Matched);
    assert_eq!(
        (totals.participations, totals.ballots, totals.counted),
        (2, 2, 2)
    );
}

#[tokio::test]
async fn nobody_sees_a_secret_tally_before_the_totals_match() {
    let world = World::new(Secrecy::Secret).await;
    let service = world.service(RecordingPdp::permitting().enforcer());
    for _ in 0..3 {
        world.apply(&world.cast(ADA, 4, noon())).await;
    }
    *world.ballots.lost.lock().unwrap() = 1;
    world.close(noon()).await;
    world.engine.run_due(noon() + seconds(2)).await.unwrap();
    let results = service.results(&user(1), ELECTION).await.unwrap();
    assert_eq!(results.stage, ResultsStage::Provisional);
    assert_eq!(
        results.reconciliation.unwrap().status,
        ReconciliationStatus::Mismatched
    );
    assert_eq!(results.questions, []);
    let live = service.live_state(&user(1), ELECTION).await.unwrap();
    assert_eq!(live.tallies, []);

    *world.ballots.lost.lock().unwrap() = 0;
    world.engine.sweep(noon() + seconds(3)).await.unwrap();
    let results = service.results(&user(1), ELECTION).await.unwrap();
    assert_eq!(chair_counts(&results.questions[0].outcome), [3, 0]);
}

/// VH-ANO-013.
#[tokio::test]
async fn a_tally_of_very_few_secret_ballots_is_held_back() {
    let world = reconciled(Secrecy::Secret, 2).await;
    let service = world.service(RecordingPdp::permitting().enforcer());
    let results = service.results(&user(1), ELECTION).await.unwrap();
    assert!(results.suppressed);
    assert_eq!(results.questions, []);
    assert_eq!(results.turnout.participated, 2);

    for (secrecy, ballots) in [
        (Secrecy::Secret, 3),
        (Secrecy::Secret, 0),
        (Secrecy::Open, 1),
    ] {
        let world = reconciled(secrecy, ballots).await;
        let service = world.service(RecordingPdp::permitting().enforcer());
        let results = service.results(&user(1), ELECTION).await.unwrap();
        assert!(!results.suppressed);
        assert_eq!(results.questions.len(), 2);
    }
}

#[tokio::test]
async fn a_voter_sees_results_once_they_are_released() {
    let world = reconciled(Secrecy::Open, 3).await;
    let service = world.service(voter_enforcer());
    let early = service.results(&user(1), ELECTION).await;
    assert!(is_denied(&early, "NOT_RELEASED"), "{early:?}");

    // Even before the engine hears of the release.
    world.change(|election| election.status = ElectionStatus::Released);
    let results = service.results(&user(1), ELECTION).await.unwrap();
    assert_eq!(results.stage, ResultsStage::Released);
    assert!(results.quorum_met);
    assert_eq!(results.reconciliation, None);
    assert_eq!(chair_counts(&results.questions[0].outcome), [3, 0]);

    *world.elections.visible.lock().unwrap() = false;
    let stranger = service.results(&user(200), ELECTION).await;
    assert!(is_denied(&stranger, "NOT_ELIGIBLE"), "{stranger:?}");
}

#[tokio::test]
async fn a_voter_follows_a_live_open_ballot_only() {
    for (secrecy, visibility, is_shown) in [
        (Secrecy::Open, ResultsVisibility::Live, true),
        (Secrecy::Open, ResultsVisibility::AfterRelease, false),
        (Secrecy::Secret, ResultsVisibility::Live, false),
    ] {
        let world = World::new(secrecy).await;
        world.change(|election| election.results_visibility = visibility);
        world.apply(&world.cast(ADA, 4, noon())).await;
        let service = world.service(voter_enforcer());
        let seen = service.results(&user(1), ELECTION).await;
        assert_eq!(seen.is_ok(), is_shown, "{secrecy:?} {visibility:?}");
        if let Ok(results) = seen {
            assert_eq!(results.stage, ResultsStage::Provisional);
        }
    }
}

/// VH-RES-016.
#[tokio::test]
async fn results_are_exported_once_they_are_released() {
    let world = reconciled(Secrecy::Open, 3).await;
    let service = world.service(RecordingPdp::permitting().enforcer());
    let early = service.export(&user(1), ELECTION, CSV).await;
    assert!(
        matches!(&early, Err(err @ CanonicalError::FailedPrecondition { .. })
            if format!("{err:?}").contains("NOT_RELEASED")),
        "{early:?}"
    );

    // Even before the engine hears of the release.
    world.change(|election| {
        election.status = ElectionStatus::Released;
        election.released_at = Some(noon());
    });
    let export = service.export(&user(1), ELECTION, CSV).await.unwrap();
    assert_eq!(export.file_name, format!("results-{ELECTION}.csv"));
    let row = "Council,2026-05-04T12:00:00+00:00,5,3,true,false,1,Chair?,Ada,3,3,100.00,";
    assert!(export.content.contains(row), "{}", export.content);

    let refused = world.service(RecordingPdp::denying().enforcer());
    assert!(is_denied(
        &refused.export(&user(1), ELECTION, CSV).await,
        ""
    ));
    let unknown = service.export(&user(1), Uuid::from_u128(9), CSV).await;
    assert!(matches!(unknown, Err(CanonicalError::NotFound { .. })));
}

/// VH-ANO-013.
#[tokio::test]
async fn an_export_holds_back_a_tally_of_very_few_secret_ballots() {
    let world = reconciled(Secrecy::Secret, 2).await;
    world.release(noon()).await;
    let service = world.service(RecordingPdp::permitting().enforcer());
    let export = service.export(&user(1), ELECTION, CSV).await.unwrap();
    assert!(
        export.content.contains(",1,Chair?,Ada,,,,\r\n"),
        "{}",
        export.content
    );
}

#[tokio::test]
async fn an_election_that_has_not_opened_is_not_found() {
    let world = World::new(Secrecy::Open).await;
    let service = world.service(RecordingPdp::permitting().enforcer());
    let missing = service.turnout(&user(1), ELECTION).await;
    assert!(matches!(missing, Err(CanonicalError::NotFound { .. })));
    // A draft of an engine that never saw it opens for nobody.
    let results = service.results(&user(1), ELECTION).await;
    assert!(matches!(results, Err(CanonicalError::NotFound { .. })));
}

#[tokio::test]
async fn turnout_is_listed_page_by_page() {
    let world = World::new(Secrecy::Open).await;
    for n in 1..=3 {
        world.change(|election| election.id = Uuid::from_u128(n));
        let mut opened = happened(Fact::Opened, noon());
        opened.election_id = Uuid::from_u128(n);
        world.apply(&opened).await;
    }
    let service = world.service(RecordingPdp::permitting().enforcer());
    let page = |cursor| {
        let query = PageQuery {
            limit: Some(2),
            cursor,
        };
        let service = &service;
        async move { service.turnouts(&user(1), query).await }
    };
    let first = page(None).await.unwrap();
    assert_eq!(first.items.len(), 2);
    let last = page(first.next_cursor).await.unwrap();
    assert_eq!(last.items[0].election_id, Uuid::from_u128(3));
    assert_eq!(last.next_cursor, None);
    assert!(matches!(
        page(Some("nonsense".to_owned())).await,
        Err(CanonicalError::InvalidArgument { .. })
    ));
}

#[tokio::test]
async fn the_overview_adds_up_the_elections_in_scope() {
    let world = World::new(Secrecy::Secret).await;
    let service = world.service(RecordingPdp::permitting().enforcer());
    world.apply(&world.cast(ADA, 4, noon())).await;
    let overview = service.overview(&user(1)).await.unwrap();
    assert_eq!((overview.open_elections, overview.ballots_cast), (1, 1));
    assert_eq!(
        (overview.scheduled_elections, overview.awaiting_release),
        (4, 0)
    );
    world.close(noon()).await;
    let overview = service.overview(&user(1)).await.unwrap();
    assert_eq!((overview.open_elections, overview.ballots_cast), (0, 0));
    assert_eq!(overview.awaiting_release, 1);
}

#[tokio::test]
async fn the_overview_counts_the_ballots_of_the_last_thirty_days() {
    let world = World::new(Secrecy::Open).await;
    let service = world.service(RecordingPdp::permitting().enforcer());
    let now = Utc::now();
    for days in [0, 1, 1, 29, 30] {
        let at = now - TimeDelta::days(days);
        world.apply(&world.cast(ADA, 4, at)).await;
    }
    let days = service.overview(&user(1)).await.unwrap().ballots_per_day;
    assert_eq!(days.len(), 30);
    let first = days[0];
    assert_eq!(first.day, (now - TimeDelta::days(29)).date_naive());
    let ballots: Vec<u64> = days.iter().map(|day| day.ballots).collect();
    assert_eq!((ballots[0], ballots[28], ballots[29]), (1, 2, 1));
    assert_eq!(ballots.iter().sum::<u64>(), 4);
}
