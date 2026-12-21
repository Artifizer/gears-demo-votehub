//! Every method asks the PDP for the resource type and action of
//! docs/arch/authorization.md §4, then answers `Unimplemented` (phase 5).

use std::sync::Arc;

use toolkit_canonical_errors::CanonicalError;
use uuid::Uuid;
use vh_gear_support::testing::{RecordingPdp, user_context};
use vh_notifications_sdk::NotificationsApi;
use vh_notifications_sdk::models::{ListQuery, NewWebhook, WebhookPatch};

use crate::contract::NotificationsLocalClient;
use crate::domain::NotificationService;
use toolkit_gts::gts_id;

const WEBHOOK: &str = gts_id!("vh.votehub.notifications.webhook.v1~");

fn client(pdp: &Arc<RecordingPdp>) -> NotificationsLocalClient {
    NotificationsLocalClient::new(Arc::new(NotificationService::new(pdp.enforcer())))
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
        &api.list_webhooks(ctx(), ListQuery::default()).await
    ));
    assert!(is_unimplemented(
        &api.create_webhook(ctx(), NewWebhook::default()).await
    ));
    assert!(is_unimplemented(&api.get_webhook(ctx(), id).await));
    assert!(is_unimplemented(
        &api.update_webhook(ctx(), id, WebhookPatch::default()).await
    ));
    assert!(is_unimplemented(&api.delete_webhook(ctx(), id).await));
    assert!(is_unimplemented(&api.test_webhook(ctx(), id).await));
    assert!(is_unimplemented(
        &api.list_deliveries(ctx(), ListQuery::default()).await
    ));
    assert!(is_unimplemented(
        &api.list_messages(ctx(), ListQuery::default()).await
    ));

    let expected: Vec<(String, String)> = [
        (WEBHOOK, "list"),
        (WEBHOOK, "configure"),
        (WEBHOOK, "get"),
        (WEBHOOK, "configure"),
        (WEBHOOK, "configure"),
        (WEBHOOK, "configure"),
        (gts_id!("vh.votehub.notifications.delivery.v1~"), "list"),
        (gts_id!("vh.votehub.notifications.message.v1~"), "list"),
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
        .get_webhook(user_context(), Uuid::from_u128(7))
        .await;
    assert!(
        matches!(result, Err(CanonicalError::PermissionDenied { .. })),
        "{result:?}"
    );
}
