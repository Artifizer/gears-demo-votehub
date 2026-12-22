//! What product administrators see of the results.

use vh_gear_support::admin::Provider;
use vh_gear_support::testing::{RecordingPdp, assert_shows_only_its_fields, user_context};
use vh_product_admin_sdk::AdminResourcesV1;
use vh_product_admin_sdk::models::AdminQuery;

use super::*;
use chrono::TimeDelta;
use vh_elections_sdk::models::Secrecy;

use crate::domain::engine::Fact;
use crate::domain::test_support::{ADA, ELECTION, World, happened, noon};

#[tokio::test]
async fn results_show_turnout_and_stage_but_no_counts_of_the_options() {
    let (world, ctx) = (World::new(Secrecy::Open).await, user_context());
    world.apply(&happened(Fact::Opened, noon())).await;
    let next_day = noon() + TimeDelta::days(1);
    for at in [noon(), noon() + TimeDelta::hours(1), next_day] {
        world.apply(&world.cast(ADA, 3, at)).await;
    }
    let view = Arc::new(AdminResults {
        db: Arc::clone(&world.db),
        store: world.store.clone(),
    });
    let provider = Provider::new("results", RecordingPdp::permitting().enforcer())
        .view(&ADMIN_RESULT, Arc::clone(&view) as _)
        .figures_from(view);
    let page = provider
        .list(&ctx, ADMIN_RESULT.type_id, AdminQuery::default())
        .await
        .unwrap();
    let item = &page.items[0];
    assert_shows_only_its_fields(&ADMIN_RESULT, item);
    assert_eq!(item.id, ELECTION);
    assert_eq!(item.data["stage"], "open");
    assert_eq!(item.data["turnout_percent"], 60.0);
    assert!(!item.data.to_string().contains(&ADA.to_string()));

    let today = noon().date_naive();
    let all = provider.figures(&ctx, today).await.unwrap();
    let (first, second) = (
        DayCount {
            day: today,
            count: 2,
        },
        DayCount {
            day: next_day.date_naive(),
            count: 1,
        },
    );
    assert_eq!(all.ballots_per_day, [first, second]);
    let later = provider.figures(&ctx, second.day).await.unwrap();
    assert_eq!(later.ballots_per_day, [second]);
}
