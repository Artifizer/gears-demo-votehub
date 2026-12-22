//! Elections as product administrators see and rename them.

use vh_gear_support::admin::Provider;
use vh_gear_support::testing::{
    RecordingPdp, admin_edit, assert_shows_only_its_fields, user_context,
};
use vh_product_admin_sdk::AdminResourcesV1;
use vh_product_admin_sdk::models::AdminQuery;

use super::*;
use crate::domain::test_support::{World, council};

fn search(q: &str) -> AdminQuery {
    AdminQuery {
        q: Some(q.to_owned()),
        ..AdminQuery::default()
    }
}

fn provider(world: &World) -> Provider {
    let view = Arc::new(AdminElections {
        db: Arc::clone(&world.db),
        service: Arc::clone(&world.service),
    });
    Provider::new("elections", RecordingPdp::permitting().enforcer())
        .view(&ADMIN_ELECTION, Arc::clone(&view) as _)
        .figures_from(view)
}

#[tokio::test]
async fn elections_are_searched_without_their_questions() {
    let (world, ctx) = (World::new().await, user_context());
    let id = world.service.create(&ctx, council()).await.unwrap().id;
    let mut other = council();
    other.title = "Budget 100%".to_owned();
    world.service.create(&ctx, other).await.unwrap();
    let provider = provider(&world);
    let type_id = ADMIN_ELECTION.type_id;

    for (q, found) in [
        (id.to_string(), 1),
        ("100%".to_owned(), 1),
        ("zzz".to_owned(), 0),
    ] {
        let page = provider.list(&ctx, type_id, search(&q)).await.unwrap();
        assert_eq!(page.items.len(), found, "{q}");
    }
    let item = provider.get(&ctx, type_id, id).await.unwrap();
    assert_shows_only_its_fields(&ADMIN_ELECTION, &item);
    assert_eq!(item.data["status"], "draft");
    assert_eq!(item.owner_tenant_id, ctx.subject_tenant_id());

    let figures = provider.figures(&ctx, NaiveDate::MIN).await.unwrap();
    assert_eq!((figures.total_elections, figures.active_elections), (2, 0));
}

#[tokio::test]
async fn an_election_is_renamed_once_and_only_from_its_current_version() {
    let (world, ctx) = (World::new().await, user_context());
    let id = world.service.create(&ctx, council()).await.unwrap().id;
    let provider = provider(&world);
    let type_id = ADMIN_ELECTION.type_id;
    let before = provider.get(&ctx, type_id, id).await.unwrap();

    let rename = admin_edit(before.version, 1, json!({"title": "Council"}));
    let done = provider
        .update(&ctx, type_id, id, rename.clone())
        .await
        .unwrap();
    assert_eq!(done.changes.len(), 1);
    assert_eq!(done.item.data["title"], "Council");
    let again = provider.update(&ctx, type_id, id, rename).await.unwrap();
    assert_eq!(again.item.version, done.item.version);

    let stale = admin_edit(before.version, 2, json!({"title": "Late"}));
    let refused = provider.update(&ctx, type_id, id, stale).await;
    assert!(matches!(refused, Err(CanonicalError::Aborted { .. })));
    let empty = admin_edit(done.item.version, 3, json!({"title": ""}));
    let refused = provider.update(&ctx, type_id, id, empty).await;
    assert!(matches!(
        refused,
        Err(CanonicalError::InvalidArgument { .. })
    ));
}

#[tokio::test]
async fn an_edit_of_the_organizer_keeps_the_key_of_the_product_administrator() {
    let (world, ctx) = (World::new().await, user_context());
    let id = world.service.create(&ctx, council()).await.unwrap().id;
    let provider = provider(&world);
    let type_id = ADMIN_ELECTION.type_id;
    let version = provider.get(&ctx, type_id, id).await.unwrap().version;
    let rename = admin_edit(version, 1, json!({"title": "Council"}));
    provider
        .update(&ctx, type_id, id, rename.clone())
        .await
        .unwrap();
    let patch = ElectionPatch {
        title: Some("Student council".to_owned()),
        ..ElectionPatch::default()
    };
    world.service.update(&ctx, id, patch).await.unwrap();
    let again = provider.update(&ctx, type_id, id, rename).await.unwrap();
    assert_eq!(again.item.data["title"], "Student council");
}
