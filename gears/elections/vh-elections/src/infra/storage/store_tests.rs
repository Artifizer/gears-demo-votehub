//! Lists, scopes and concurrent changes of the store.

use toolkit_security::AccessScope;
use toolkit_security::access_scope::{ScopeConstraint, ScopeFilter};
use toolkit_security::pep_properties::OWNER_TENANT_ID;
use uuid::Uuid;
use vh_elections_sdk::models::{ElectionKind, ListQuery};
use vh_gear_support::pep::COLLECTION_ID;
use vh_gear_support::testing::user_context;

use crate::domain::ports::{Change, ElectionStore, StoreError};
use crate::domain::test_support::{COLLECTION, GENERAL, World, council};

fn query(filter: Option<&str>, orderby: Option<&str>, cursor: Option<String>) -> ListQuery {
    ListQuery {
        filter: filter.map(str::to_owned),
        orderby: orderby.map(str::to_owned),
        limit: Some(2),
        cursor,
    }
}

#[tokio::test]
async fn lists_are_filtered_ordered_and_paged() {
    let world = World::new().await;
    let (api, ctx) = (&world.service, user_context());
    for title in ["C", "A", "D", "B"] {
        let mut new = council();
        title.clone_into(&mut new.title);
        api.create(&ctx, new).await.unwrap();
    }
    let titles = |page: &vh_elections_sdk::models::ElectionPage| {
        page.items
            .iter()
            .map(|e| e.title.clone())
            .collect::<Vec<_>>()
    };
    let filter = Some("status eq 'draft' and title ne 'C'");
    let first = api
        .list(&ctx, query(filter, Some("title asc"), None))
        .await
        .unwrap();
    assert_eq!(titles(&first), ["A", "B"]);
    let second = api
        .list(&ctx, query(filter, None, first.next_cursor))
        .await
        .unwrap();
    assert_eq!(titles(&second), ["D"]);
    assert_eq!(second.next_cursor, None);
    let by_time = api.list(&ctx, query(None, None, None)).await.unwrap();
    let rest = api
        .list(&ctx, query(None, None, by_time.next_cursor))
        .await
        .unwrap();
    assert_eq!(rest.items.len(), 2);

    for bad in [
        query(Some("secret_field eq 1"), None, None),
        query(None, Some("nothing asc"), None),
        query(None, None, Some("x".to_owned())),
    ] {
        assert!(api.list(&ctx, bad.clone()).await.is_err(), "{bad:?}");
    }
}

#[tokio::test]
async fn elections_are_filtered_by_kind() {
    let world = World::new().await;
    let (api, ctx) = (&world.service, user_context());
    for kind in [
        ElectionKind::Election,
        ElectionKind::Poll,
        ElectionKind::Survey,
    ] {
        let mut new = council();
        new.kind = kind;
        api.create(&ctx, new).await.unwrap();
    }
    let polls = api
        .list(&ctx, query(Some("kind eq 'poll'"), None, None))
        .await
        .unwrap();
    let kinds: Vec<_> = polls.items.iter().map(|e| e.kind).collect();
    assert_eq!(kinds, [ElectionKind::Poll]);
}

#[tokio::test]
async fn a_scope_hides_other_tenants_and_a_stale_change_is_refused() {
    let world = World::new().await;
    let (api, ctx) = (&world.service, user_context());
    let id = api.create(&ctx, council()).await.unwrap().id;
    let store = &world.store;
    let own = AccessScope::for_tenant(ctx.subject_tenant_id());
    let foreign = AccessScope::for_tenant(Uuid::from_u128(404));
    assert!(store.find(&foreign, id).await.unwrap().is_none());
    assert_eq!(
        store
            .list(&foreign, &ListQuery::default())
            .await
            .unwrap()
            .items,
        []
    );

    let stored = store.find(&own, id).await.unwrap().unwrap();
    let change = || Change {
        election: stored.election.clone(),
        revision: stored.revision,
        unit_held: false,
        definition: true,
        snapshot: None,
        notices: Vec::new(),
        admin_edit: None,
    };
    assert!(!store.save(&foreign, change()).await.unwrap());
    assert!(!store.delete(&foreign, &stored).await.unwrap());
    assert!(store.save(&own, change()).await.unwrap());
    assert!(
        !store.save(&own, change()).await.unwrap(),
        "the revision moved on"
    );
    assert!(!store.delete(&own, &stored).await.unwrap());

    let mut election = stored.election.clone();
    election.id = Uuid::from_u128(8);
    let refused = store.insert(&foreign, &election).await;
    assert!(matches!(refused, Err(StoreError::Failed(_))), "{refused:?}");
}

#[tokio::test]
async fn a_large_electorate_is_frozen_in_chunks() {
    let world = World::new().await;
    let (api, ctx) = (&world.service, user_context());
    let id = api.create(&ctx, council()).await.unwrap().id;
    let own = AccessScope::for_tenant(ctx.subject_tenant_id());
    let stored = world.store.find(&own, id).await.unwrap().unwrap();
    let voters = (0..2500u128).map(Uuid::from_u128).collect();
    let mut change = Change {
        election: stored.election.clone(),
        revision: stored.revision,
        unit_held: false,
        definition: false,
        snapshot: Some(voters),
        notices: Vec::new(),
        admin_edit: None,
    };
    change.election.eligible_count = Some(2500);
    assert!(world.store.save(&own, change).await.unwrap());
    let last = world
        .store
        .voters(&stored.election, Some(Uuid::from_u128(2497)), 10);
    assert_eq!(last.await.unwrap(), [2498, 2499].map(Uuid::from_u128));
}

#[tokio::test]
async fn a_scope_of_a_collection_hides_the_other_elections_of_the_tenant() {
    let world = World::new().await;
    let (api, ctx) = (&world.service, user_context());
    let mut new = council();
    new.collection_group_id = Some(COLLECTION);
    let inside = api.create(&ctx, new).await.unwrap();
    // It names no collection, so it goes to the default one.
    let outside = api.create(&ctx, council()).await.unwrap();
    assert_eq!(outside.collection_group_id, Some(GENERAL));

    let limited = AccessScope::single(ScopeConstraint::new(vec![
        ScopeFilter::in_uuids(OWNER_TENANT_ID, vec![ctx.subject_tenant_id()]),
        ScopeFilter::eq(COLLECTION_ID, COLLECTION),
    ]));
    let store = &world.store;
    let listed = store.list(&limited, &ListQuery::default()).await.unwrap();
    let ids: Vec<Uuid> = listed.items.iter().map(|e| e.id).collect();
    assert_eq!(ids, [inside.id]);
    // Its questions are read too.
    let found = store.find(&limited, inside.id).await.unwrap().unwrap();
    assert_eq!(found.election, inside);
    assert!(store.find(&limited, outside.id).await.unwrap().is_none());
    assert!(store.insert(&limited, &outside).await.is_err());
}
