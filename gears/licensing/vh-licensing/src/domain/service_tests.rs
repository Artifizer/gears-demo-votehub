//! Every method asks the PDP for the resource type and action of
//! docs/arch/authorization.md §4, then answers `Unimplemented` (phase 5).

use std::sync::Arc;

use toolkit_canonical_errors::CanonicalError;
use uuid::Uuid;
use vh_gear_support::testing::{RecordingPdp, user_context};
use vh_licensing_sdk::LicensingApi;
use vh_licensing_sdk::models::{NewAccount, PlanChange, PlanId};

use crate::contract::LicensingLocalClient;
use crate::domain::LicensingService;
use toolkit_gts::gts_id;

const LICENSE: &str = gts_id!("vh.votehub.licensing.license.v1~");

fn client(pdp: &Arc<RecordingPdp>) -> LicensingLocalClient {
    LicensingLocalClient::new(Arc::new(LicensingService::new(pdp.enforcer())))
}

fn is_unimplemented<T>(result: &Result<T, CanonicalError>) -> bool {
    matches!(result, Err(CanonicalError::Unimplemented { .. }))
}

#[tokio::test]
async fn every_method_asks_the_pdp_then_answers_unimplemented() {
    let pdp = RecordingPdp::permitting();
    let api = client(&pdp);
    let change = PlanChange {
        plan: PlanId::TownHall,
    };
    let account = NewAccount {
        account_id: Uuid::from_u128(9),
    };

    assert!(is_unimplemented(&api.get_catalog(user_context()).await));
    assert!(is_unimplemented(&api.get_license(user_context()).await));
    assert!(is_unimplemented(
        &api.change_plan(user_context(), change).await
    ));
    assert!(is_unimplemented(
        &api.provision_account(user_context(), account).await
    ));

    let expected: Vec<(String, String)> = [
        (gts_id!("vh.votehub.licensing.catalog.v1~"), "get"),
        (LICENSE, "get"),
        (LICENSE, "update"),
        (LICENSE, "update"),
    ]
    .into_iter()
    .map(|(r, a)| (r.to_owned(), a.to_owned()))
    .collect();
    assert_eq!(pdp.asked(), expected);
}

#[tokio::test]
async fn a_refusal_is_permission_denied() {
    let pdp = RecordingPdp::denying();
    let result = client(&pdp).get_license(user_context()).await;
    assert!(
        matches!(result, Err(CanonicalError::PermissionDenied { .. })),
        "{result:?}"
    );
}
