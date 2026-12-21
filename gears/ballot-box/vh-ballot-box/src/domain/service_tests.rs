//! Every method asks the PDP for the resource type and action of
//! docs/arch/authorization.md §4, then answers `Unimplemented` (phase 5).

use std::sync::Arc;

use toolkit_canonical_errors::CanonicalError;
use uuid::Uuid;
use vh_ballot_box_sdk::BallotBoxApi;
use vh_ballot_box_sdk::models::{NewBallot, PageQuery};
use vh_gear_support::testing::{RecordingPdp, user_context};

use crate::contract::BallotBoxLocalClient;
use crate::domain::BallotService;
use toolkit_gts::gts_id;

fn client(pdp: &Arc<RecordingPdp>) -> BallotBoxLocalClient {
    BallotBoxLocalClient::new(Arc::new(BallotService::new(pdp.enforcer())))
}

fn is_unimplemented<T>(result: &Result<T, CanonicalError>) -> bool {
    matches!(result, Err(CanonicalError::Unimplemented { .. }))
}

#[tokio::test]
async fn every_method_asks_the_pdp_then_answers_unimplemented() {
    let pdp = RecordingPdp::permitting();
    let api = client(&pdp);
    let id = Uuid::from_u128(7);

    assert!(is_unimplemented(
        &api.get_ballot_form(user_context(), id).await
    ));
    assert!(is_unimplemented(
        &api.cast_ballot(user_context(), id, NewBallot::default())
            .await
    ));
    assert!(is_unimplemented(
        &api.my_participations(user_context(), PageQuery::default())
            .await
    ));
    assert!(is_unimplemented(
        &api.count_ballots(user_context(), id).await
    ));
    assert!(is_unimplemented(
        &api.list_sealed_ballots(user_context(), id, PageQuery::default())
            .await
    ));

    let expected: Vec<(String, String)> = [
        (gts_id!("vh.votehub.ballot_box.ballot_form.v1~"), "get"),
        (gts_id!("vh.votehub.ballot_box.ballot.v1~"), "cast"),
        (gts_id!("vh.votehub.ballot_box.participation.v1~"), "list"),
        (gts_id!("vh.votehub.ballot_box.sealed_ballot.v1~"), "count"),
        (gts_id!("vh.votehub.ballot_box.sealed_ballot.v1~"), "list"),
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
        .cast_ballot(user_context(), Uuid::from_u128(7), NewBallot::default())
        .await;
    assert!(
        matches!(result, Err(CanonicalError::PermissionDenied { .. })),
        "{result:?}"
    );
}
