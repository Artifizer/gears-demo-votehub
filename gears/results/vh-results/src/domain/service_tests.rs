//! Every method asks the PDP for the resource type and action of
//! docs/arch/authorization.md §4, then answers `Unimplemented` (phase 5).

use std::sync::Arc;

use toolkit_canonical_errors::CanonicalError;
use uuid::Uuid;
use vh_gear_support::testing::{RecordingPdp, user_context};
use vh_results_sdk::ResultsApi;
use vh_results_sdk::models::{ExportFormat, NewExport};

use crate::contract::ResultsLocalClient;
use crate::domain::ResultsService;
use toolkit_gts::gts_id;

fn client(pdp: &Arc<RecordingPdp>) -> ResultsLocalClient {
    ResultsLocalClient::new(Arc::new(ResultsService::new(pdp.enforcer())))
}

fn is_unimplemented<T>(result: &Result<T, CanonicalError>) -> bool {
    matches!(result, Err(CanonicalError::Unimplemented { .. }))
}

#[tokio::test]
async fn every_method_asks_the_pdp_then_answers_unimplemented() {
    let pdp = RecordingPdp::permitting();
    let api = client(&pdp);
    let id = Uuid::from_u128(7);
    let export = NewExport {
        format: ExportFormat::Csv,
    };

    assert!(is_unimplemented(
        &api.get_live_state(user_context(), id).await
    ));
    assert!(is_unimplemented(&api.get_turnout(user_context(), id).await));
    assert!(is_unimplemented(&api.get_results(user_context(), id).await));
    assert!(is_unimplemented(&api.get_overview(user_context()).await));
    assert!(is_unimplemented(
        &api.create_export(user_context(), id, export).await
    ));

    let expected: Vec<(String, String)> = [
        (gts_id!("vh.votehub.results.turnout.v1~"), "get"),
        (gts_id!("vh.votehub.results.turnout.v1~"), "get"),
        (gts_id!("vh.votehub.results.result.v1~"), "get"),
        (gts_id!("vh.votehub.results.overview.v1~"), "get"),
        (gts_id!("vh.votehub.results.export.v1~"), "create"),
    ]
    .into_iter()
    .map(|(r, a)| (r.to_owned(), a.to_owned()))
    .collect();
    assert_eq!(pdp.asked(), expected);
}

#[tokio::test]
async fn a_refusal_is_permission_denied() {
    let pdp = RecordingPdp::denying();
    let result = client(&pdp).get_overview(user_context()).await;
    assert!(
        matches!(result, Err(CanonicalError::PermissionDenied { .. })),
        "{result:?}"
    );
}
