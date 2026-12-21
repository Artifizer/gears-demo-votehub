use toolkit_canonical_errors::CanonicalError;
use uuid::Uuid;
use vh_product_admin_sdk::AdminResourcesV1;
use vh_product_admin_sdk::models::AdminQuery;

use super::{AdminType, StubAdminResources};
use crate::testing::{RecordingPdp, user_context};
use toolkit_gts::gts_id;

const ELECTION: &str = gts_id!("vh.votehub.admin.election.v1~");
const TYPES: &[AdminType] = &[AdminType {
    type_id: ELECTION,
    display_name: "Elections",
    fields: &["title", "status"],
    editable: &["title"],
}];

#[tokio::test]
async fn describe_lists_the_types_with_their_editable_fields() {
    let pdp = RecordingPdp::permitting();
    let provider = StubAdminResources::new("elections", TYPES, pdp.enforcer());
    let types = provider.describe(&user_context()).await.unwrap();
    assert_eq!(types.len(), 1);
    assert_eq!(types[0].actions, ["list", "get", "update"]);
    let read_only: Vec<bool> = types[0].fields.iter().map(|f| f.read_only).collect();
    assert_eq!(read_only, [false, true]);
    assert!(pdp.asked().is_empty());
}

#[tokio::test]
async fn an_owned_type_is_authorized_then_unimplemented() {
    let pdp = RecordingPdp::permitting();
    let provider = StubAdminResources::new("elections", TYPES, pdp.enforcer());
    let listed = provider
        .list(&user_context(), ELECTION, AdminQuery::default())
        .await;
    assert!(
        matches!(listed, Err(CanonicalError::Unimplemented { .. })),
        "{listed:?}"
    );
    let got = provider
        .get(&user_context(), ELECTION, Uuid::from_u128(1))
        .await;
    assert!(
        matches!(got, Err(CanonicalError::Unimplemented { .. })),
        "{got:?}"
    );
    assert_eq!(
        pdp.asked(),
        [
            (ELECTION.to_owned(), "list".to_owned()),
            (ELECTION.to_owned(), "get".to_owned())
        ]
    );
}

#[tokio::test]
async fn another_gears_type_is_not_found_without_asking() {
    let pdp = RecordingPdp::permitting();
    let provider = StubAdminResources::new("elections", TYPES, pdp.enforcer());
    let result = provider
        .list(
            &user_context(),
            gts_id!("vh.votehub.admin.delivery.v1~"),
            AdminQuery::default(),
        )
        .await;
    assert!(
        matches!(result, Err(CanonicalError::NotFound { .. })),
        "{result:?}"
    );
    assert!(pdp.asked().is_empty());
}
