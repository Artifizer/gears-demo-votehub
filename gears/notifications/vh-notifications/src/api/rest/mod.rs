//! REST routes of Notification Manager (`/cf/notifications/v1`).
//!
//! Most routes are generated from [`vh_notifications_sdk::NotificationsApiRest`]. The
//! test action (`POST /webhooks/{id}:test`) is served on a hand-registered `POST
//! /webhooks/{id}` route that splits the suffix (see [`vh_notifications_sdk::rest`]).

use std::sync::Arc;

use axum::extract::Path;
use axum::http::StatusCode;
use axum::{Extension, Json, Router};
use toolkit::api::OpenApiRegistry;
use toolkit::api::operation_builder::OperationBuilder;
use toolkit_canonical_errors::CanonicalError;
use toolkit_security::SecurityContext;
use uuid::Uuid;
use vh_notifications_sdk::models::Delivery;
use vh_notifications_sdk::{NotificationsApi, WebhookResourceError};

/// Registers every route of the contract on `router`.
pub fn register_routes(
    router: Router,
    openapi: &dyn OpenApiRegistry,
    service: Arc<dyn NotificationsApi>,
) -> Router {
    let router = vh_notifications_sdk::rest::register_notifications_api_rest_routes(
        router,
        openapi,
        Arc::clone(&service),
    );
    OperationBuilder::post("/notifications/v1/webhooks/{id}")
        .operation_id("notifications.test_webhook")
        .summary("Test a webhook: {id}:test")
        .description(
            "Sends a signed test event to the webhook now and returns the delivery. The \
             segment is the webhook id followed by `:test` (gears-rust#4463).",
        )
        .authenticated()
        .no_license_required()
        .exposed()
        .path_param("id", "Webhook id with the action suffix: `<id>:test`")
        .handler(
            move |Extension(ctx): Extension<SecurityContext>, Path(segment): Path<String>| {
                let service = Arc::clone(&service);
                async move {
                    let id = split_test(&segment)?;
                    service.test_webhook(ctx, id).await.map(Json)
                }
            },
        )
        .json_response_with_schema::<Delivery>(openapi, StatusCode::OK, "The test delivery")
        .standard_errors(openapi)
        .register(router, openapi)
}

/// Parses `<uuid>:test`.
///
/// # Errors
/// `InvalidArgument` for another action or an invalid id.
pub fn split_test(segment: &str) -> Result<Uuid, CanonicalError> {
    let invalid = |description: &str| {
        WebhookResourceError::invalid_argument()
            .with_field_violation("id", description, "INVALID_PATH")
            .create()
    };
    let id = segment
        .strip_suffix(":test")
        .ok_or_else(|| invalid("expected `<webhook id>:test`"))?;
    Uuid::parse_str(id).map_err(|_| invalid("the webhook id must be a UUID"))
}

#[cfg(test)]
mod tests {
    use toolkit_canonical_errors::CanonicalError;
    use uuid::Uuid;

    use super::split_test;

    #[test]
    fn the_test_suffix_is_split_off_the_id() {
        let id = Uuid::from_u128(42);
        assert_eq!(split_test(&format!("{id}:test")).unwrap(), id);
        for segment in [
            "no-colon",
            "00000000-0000-0000-0000-00000000002a:fire",
            "x:test",
        ] {
            assert!(
                matches!(
                    split_test(segment),
                    Err(CanonicalError::InvalidArgument { .. })
                ),
                "{segment}"
            );
        }
    }
}
