//! Every method asks the PDP for the resource type and action of
//! docs/arch/authorization.md §4, then answers `Unimplemented` (phase 5).

use std::sync::Arc;

use toolkit_canonical_errors::CanonicalError;
use uuid::Uuid;
use vh_elections_sdk::ElectionsApi;
use vh_elections_sdk::models::{ElectionPatch, EligibilityQuery, ListQuery};
use vh_gear_support::testing::{RecordingPdp, user_context};

use crate::contract::ElectionsLocalClient;
use crate::domain::ElectionService;
use toolkit_gts::gts_id;

const ELECTION: &str = gts_id!("vh.votehub.elections.election.v1~");
const ELIGIBILITY: &str = gts_id!("vh.votehub.elections.eligibility.v1~");

fn client(pdp: &Arc<RecordingPdp>) -> ElectionsLocalClient {
    ElectionsLocalClient::new(Arc::new(ElectionService::new(pdp.enforcer())))
}

fn is_unimplemented<T>(result: &Result<T, CanonicalError>) -> bool {
    matches!(result, Err(CanonicalError::Unimplemented { .. }))
}

#[tokio::test]
async fn every_method_asks_the_pdp_then_answers_unimplemented() {
    let pdp = RecordingPdp::permitting();
    let api = client(&pdp);
    let ctx = user_context;
    let id = Uuid::from_u128(7);

    assert!(is_unimplemented(
        &api.list_elections(ctx(), ListQuery::default()).await
    ));
    assert!(is_unimplemented(&api.get_election(ctx(), id).await));
    assert!(is_unimplemented(
        &api.update_election(ctx(), id, ElectionPatch::default())
            .await
    ));
    assert!(is_unimplemented(&api.delete_election(ctx(), id).await));
    assert!(is_unimplemented(&api.schedule_election(ctx(), id).await));
    assert!(is_unimplemented(&api.unschedule_election(ctx(), id).await));
    assert!(is_unimplemented(&api.open_election(ctx(), id).await));
    assert!(is_unimplemented(&api.close_election(ctx(), id).await));
    assert!(is_unimplemented(&api.release_election(ctx(), id).await));
    assert!(is_unimplemented(
        &api.get_eligibility(ctx(), id, EligibilityQuery::default())
            .await
    ));
    let members = EligibilityQuery {
        members: Some(true),
        ..EligibilityQuery::default()
    };
    assert!(is_unimplemented(
        &api.get_eligibility(ctx(), id, members).await
    ));
    assert!(is_unimplemented(
        &api.my_elections(ctx(), ListQuery::default()).await
    ));
    assert!(is_unimplemented(&api.get_for_voting(ctx(), id).await));
    assert!(is_unimplemented(
        &api.is_in_snapshot(ctx(), id, Uuid::from_u128(8)).await
    ));

    let expected: Vec<(String, String)> = [
        (ELECTION, "list"),
        (ELECTION, "get"),
        (ELECTION, "update"),
        (ELECTION, "delete"),
        (ELECTION, "schedule"),
        (ELECTION, "unschedule"),
        (ELECTION, "open"),
        (ELECTION, "close"),
        (ELECTION, "release"),
        (ELIGIBILITY, "get"),
        (ELIGIBILITY, "list"),
        (ELIGIBILITY, "get"),
        (ELECTION, "list_eligible"),
        (ELECTION, "get_eligible"),
        (ELECTION, "get_eligible"),
    ]
    .into_iter()
    .map(|(r, a)| (r.to_owned(), a.to_owned()))
    .collect();
    assert_eq!(pdp.asked(), expected);
}

#[tokio::test]
async fn a_refusal_is_permission_denied() {
    let pdp = RecordingPdp::denying();
    let result = client(&pdp)
        .get_election(user_context(), Uuid::from_u128(7))
        .await;
    assert!(
        matches!(result, Err(CanonicalError::PermissionDenied { .. })),
        "{result:?}"
    );
}
