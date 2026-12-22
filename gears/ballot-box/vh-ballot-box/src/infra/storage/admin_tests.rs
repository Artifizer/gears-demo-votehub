//! What product administrators see of the ballots.

use vh_gear_support::admin::Provider;
use vh_gear_support::testing::{RecordingPdp, assert_shows_only_its_fields, user_context};
use vh_product_admin_sdk::AdminResourcesV1;
use vh_product_admin_sdk::models::AdminQuery;

use super::*;
use crate::domain::test_support::{ADA, ELECTION, TENANT, World, ballot, voter};
use vh_elections_sdk::models::Secrecy;

#[tokio::test]
async fn ballots_are_counted_without_a_voter_or_a_choice() {
    let ctx = user_context();
    for secrecy in [Secrecy::Open, Secrecy::Secret] {
        let world = World::new(secrecy).await;
        world
            .service
            .cast(&voter(1), ELECTION, ballot(ADA))
            .await
            .unwrap();
        let db = Arc::new(DBProvider::<DbError>::new(world.db.clone()));
        let provider = Provider::new("ballot-box", RecordingPdp::permitting().enforcer())
            .view(&ADMIN_BALLOT_COUNTER, Arc::new(AdminCounters(db)));
        let type_id = ADMIN_BALLOT_COUNTER.type_id;
        let page = provider
            .list(&ctx, type_id, AdminQuery::default())
            .await
            .unwrap();
        let [item] = page.items.as_slice() else {
            panic!("one counter expected: {page:?}")
        };
        assert_eq!(*item, provider.get(&ctx, type_id, ELECTION).await.unwrap());
        assert_shows_only_its_fields(&ADMIN_BALLOT_COUNTER, item);
        assert_eq!((item.id, item.owner_tenant_id), (ELECTION, TENANT));
        assert_eq!(item.data["accepted"], 1);
        let text = item.data.to_string();
        for private in [voter(1).subject_id(), ADA] {
            assert!(!text.contains(&private.to_string()), "{text}");
        }
        let nobody = AccessScope::for_tenant(Uuid::from_u128(404));
        let hidden = provider_view(&world).get(&nobody, ELECTION).await.unwrap();
        assert!(hidden.is_none());
    }
}

fn provider_view(world: &World) -> AdminCounters {
    AdminCounters(Arc::new(DBProvider::<DbError>::new(world.db.clone())))
}
