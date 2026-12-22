//! Every method asks the PDP with an admin resource type; bad type ids and reasons are
//! refused before that.

use toolkit_canonical_errors::CanonicalError;
use toolkit_gts::gts_id;
use uuid::Uuid;
use vh_gear_support::testing::{RecordingPdp, admin_edit, user_context};
use vh_product_admin_sdk::ProductAdminApi;
use vh_product_admin_sdk::models::{AdminQuery, AuditQuery};

use crate::contract::ProductAdminLocalClient;
use crate::domain::test_support::{ELECTION, ID, World};
use serde_json::json;

#[tokio::test]
async fn every_method_asks_the_pdp_and_answers_from_the_gears() {
    let pdp = RecordingPdp::permitting();
    let world = World::with(&pdp).await;
    let api = ProductAdminLocalClient::new(world.service);
    let ctx = user_context;
    let election = || ELECTION.type_id.to_owned();

    let registry = api.list_resource_types(ctx()).await.unwrap();
    assert_eq!(registry.types.len(), 1);
    assert_eq!(registry.types[0].gear, "elections");
    let found = api
        .search_resources(ctx(), election(), AdminQuery::default())
        .await
        .unwrap();
    let one = api.get_resource(ctx(), election(), ID).await.unwrap();
    assert_eq!(found.items, [one]);
    let edit = admin_edit(1, 1, json!({"title": "Senate"}));
    api.update_resource(ctx(), election(), ID, edit)
        .await
        .unwrap();
    let overview = api.get_platform_overview(ctx()).await.unwrap();
    assert_eq!((overview.organizations, overview.departments), (1, 1));
    // The users of the root tenant count too.
    assert_eq!((overview.users, overview.total_elections), (6, 1));
    assert_eq!(overview.signups_per_day[29].count, 1);
    let audit = api.list_audit(ctx(), AuditQuery::default()).await.unwrap();
    assert_eq!(audit.items.len(), 1);

    let expected: Vec<(String, String)> = [
        (gts_id!("vh.votehub.admin.registry.v1~"), "describe"),
        (ELECTION.type_id, "list"),
        (ELECTION.type_id, "get"),
        (ELECTION.type_id, "update"),
        (gts_id!("vh.votehub.admin.overview.v1~"), "get"),
        (gts_id!("vh.votehub.admin.audit_record.v1~"), "list"),
    ]
    .into_iter()
    .map(|(r, a)| (r.to_owned(), a.to_owned()))
    .collect();
    assert_eq!(pdp.asked(), expected);
}

#[tokio::test]
async fn a_tenant_type_or_a_short_reason_is_refused_before_the_pdp() {
    let pdp = RecordingPdp::permitting();
    let api = ProductAdminLocalClient::new(World::with(&pdp).await.service);
    for type_id in [
        gts_id!("vh.votehub.elections.election.v1~"),
        "vh.votehub.admin.*",
        "nonsense",
    ] {
        let result = api
            .get_resource(user_context(), type_id.to_owned(), ID)
            .await;
        assert!(
            matches!(result, Err(CanonicalError::InvalidArgument { .. })),
            "{type_id}: {result:?}"
        );
    }
    for reason in ["short", "          a          ", &"x".repeat(501)] {
        let mut edit = admin_edit(1, 1, json!({"title": "Senate"}));
        reason.clone_into(&mut edit.reason);
        let result = api
            .update_resource(user_context(), ELECTION.type_id.to_owned(), ID, edit)
            .await;
        assert!(
            matches!(result, Err(CanonicalError::InvalidArgument { .. })),
            "{result:?}"
        );
    }
    assert!(pdp.asked().is_empty());
}

#[tokio::test]
async fn a_type_no_gear_has_is_not_found() {
    let api = ProductAdminLocalClient::new(World::new().await.service);
    let unknown = gts_id!("vh.votehub.admin.unknown.v1~").to_owned();
    let result = api.get_resource(user_context(), unknown, Uuid::nil()).await;
    assert!(matches!(result, Err(CanonicalError::NotFound { .. })));
}

#[tokio::test]
async fn a_refusal_is_permission_denied_and_changes_nothing() {
    let world = World::with(&RecordingPdp::denying()).await;
    let api = ProductAdminLocalClient::new(std::sync::Arc::clone(&world.service));
    let edit = admin_edit(1, 1, json!({"title": "Senate"}));
    let refusals = [
        api.get_platform_overview(user_context()).await.err(),
        api.list_audit(user_context(), AuditQuery::default())
            .await
            .err(),
        api.update_resource(user_context(), ELECTION.type_id.to_owned(), ID, edit)
            .await
            .err(),
    ];
    for refusal in refusals {
        assert!(
            matches!(refusal, Some(CanonicalError::PermissionDenied { .. })),
            "{refusal:?}"
        );
    }
    assert_eq!(world.gear.title(), "Council");
}
