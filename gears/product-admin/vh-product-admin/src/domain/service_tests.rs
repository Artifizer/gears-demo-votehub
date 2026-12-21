//! Every method asks the PDP with an admin resource type, then answers `Unimplemented`
//! (phase 5); bad type ids and reasons are refused before the PDP is asked.

use std::sync::Arc;

use serde_json::json;
use toolkit_canonical_errors::CanonicalError;
use uuid::Uuid;
use vh_gear_support::testing::{RecordingPdp, user_context};
use vh_product_admin_sdk::ProductAdminApi;
use vh_product_admin_sdk::models::{AdminQuery, AdminUpdate, AuditQuery};

use crate::contract::ProductAdminLocalClient;
use crate::domain::ProductAdminService;
use toolkit_gts::gts_id;

const ELECTION: &str = gts_id!("vh.votehub.admin.election.v1~");

fn client(pdp: &Arc<RecordingPdp>) -> ProductAdminLocalClient {
    ProductAdminLocalClient::new(Arc::new(ProductAdminService::new(pdp.enforcer())))
}

fn is_unimplemented<T>(result: &Result<T, CanonicalError>) -> bool {
    matches!(result, Err(CanonicalError::Unimplemented { .. }))
}

fn change(reason: &str) -> AdminUpdate {
    AdminUpdate {
        patch: json!({"title": "Council 2027"}),
        reason: reason.to_owned(),
        version: 1,
        idempotency_key: Uuid::from_u128(5),
    }
}

#[tokio::test]
async fn every_method_asks_the_pdp_then_answers_unimplemented() {
    let pdp = RecordingPdp::permitting();
    let api = client(&pdp);
    let ctx = user_context;
    let id = Uuid::from_u128(7);
    let election = || ELECTION.to_owned();

    assert!(is_unimplemented(&api.list_resource_types(ctx()).await));
    assert!(is_unimplemented(
        &api.search_resources(ctx(), election(), AdminQuery::default())
            .await
    ));
    assert!(is_unimplemented(
        &api.get_resource(ctx(), election(), id).await
    ));
    assert!(is_unimplemented(
        &api.update_resource(ctx(), election(), id, change("typo in the title"))
            .await
    ));
    assert!(is_unimplemented(&api.get_platform_overview(ctx()).await));
    assert!(is_unimplemented(
        &api.list_audit(ctx(), AuditQuery::default()).await
    ));

    let expected: Vec<(String, String)> = [
        (gts_id!("vh.votehub.admin.registry.v1~"), "describe"),
        (ELECTION, "list"),
        (ELECTION, "get"),
        (ELECTION, "update"),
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
    let api = client(&pdp);
    let id = Uuid::from_u128(7);
    for type_id in [
        gts_id!("vh.votehub.elections.election.v1~"),
        "vh.votehub.admin.*",
        "nonsense",
    ] {
        let result = api
            .get_resource(user_context(), type_id.to_owned(), id)
            .await;
        assert!(
            matches!(result, Err(CanonicalError::InvalidArgument { .. })),
            "{type_id}: {result:?}"
        );
    }
    let result = api
        .update_resource(user_context(), ELECTION.to_owned(), id, change("short"))
        .await;
    assert!(
        matches!(result, Err(CanonicalError::InvalidArgument { .. })),
        "{result:?}"
    );
    assert!(pdp.asked().is_empty());
}

#[tokio::test]
async fn a_refusal_is_permission_denied() {
    let pdp = RecordingPdp::denying();
    let result = client(&pdp).get_platform_overview(user_context()).await;
    assert!(
        matches!(result, Err(CanonicalError::PermissionDenied { .. })),
        "{result:?}"
    );
}
