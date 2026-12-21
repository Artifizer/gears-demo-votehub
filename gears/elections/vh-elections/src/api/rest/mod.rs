//! REST routes of Election Manager (`/cf/elections/v1`).
//!
//! Most routes are generated from [`vh_elections_sdk::ElectionsApiRest`], so the routes,
//! their `OpenAPI` description and the generated client come from one declaration. The
//! five lifecycle actions (`{id}:schedule`, `:unschedule`, `:open`, `:close`,
//! `:release`) share one hand-registered `POST /elections/{id}` route that splits the
//! action suffix off the segment (see [`vh_elections_sdk::rest`]).

use std::sync::Arc;

use axum::extract::Path;
use axum::http::StatusCode;
use axum::{Extension, Json, Router};
use toolkit::api::OpenApiRegistry;
use toolkit::api::operation_builder::OperationBuilder;
use toolkit_canonical_errors::CanonicalError;
use toolkit_security::SecurityContext;
use uuid::Uuid;
use vh_elections_sdk::models::Election;
use vh_elections_sdk::{ElectionResourceError, ElectionsApi};

/// Lifecycle actions served on `POST /elections/{id}:<action>`.
pub const LIFECYCLE_ACTIONS: &[&str] = &["schedule", "unschedule", "open", "close", "release"];

/// Registers every route of the contract on `router`.
pub fn register_routes(
    router: Router,
    openapi: &dyn OpenApiRegistry,
    service: Arc<dyn ElectionsApi>,
) -> Router {
    let router = vh_elections_sdk::rest::register_elections_api_rest_routes(
        router,
        openapi,
        Arc::clone(&service),
    );
    register_lifecycle_route(router, openapi, service)
}

fn register_lifecycle_route(
    router: Router,
    openapi: &dyn OpenApiRegistry,
    service: Arc<dyn ElectionsApi>,
) -> Router {
    OperationBuilder::post("/elections/v1/elections/{id}")
        .operation_id("elections.lifecycle_action")
        .summary("Lifecycle action: {id}:schedule, :unschedule, :open, :close or :release")
        .description(
            "Moves the election through its state machine (DESIGN 7.1). The segment is the \
             election id followed by the action, for example `<id>:open`; one route serves \
             the five actions because the router cannot mix a parameter with literal text \
             in one segment (gears-rust#4463).",
        )
        .authenticated()
        .no_license_required()
        .exposed()
        .path_param(
            "id",
            "Election id with the action suffix: `<id>:schedule`, `:unschedule`, `:open`, \
             `:close` or `:release`",
        )
        .handler(
            move |Extension(ctx): Extension<SecurityContext>, Path(segment): Path<String>| {
                let service = Arc::clone(&service);
                async move { lifecycle(service.as_ref(), ctx, &segment).await.map(Json) }
            },
        )
        .json_response_with_schema::<Election>(
            openapi,
            StatusCode::OK,
            "The election after the transition",
        )
        .standard_errors(openapi)
        .register(router, openapi)
}

/// Dispatches `<id>:<action>` to the contract method of the action.
async fn lifecycle(
    service: &dyn ElectionsApi,
    ctx: SecurityContext,
    segment: &str,
) -> Result<Election, CanonicalError> {
    let (id, action) = split_action(segment)?;
    match action {
        "schedule" => service.schedule_election(ctx, id).await,
        "unschedule" => service.unschedule_election(ctx, id).await,
        "open" => service.open_election(ctx, id).await,
        "close" => service.close_election(ctx, id).await,
        _ => service.release_election(ctx, id).await,
    }
}

/// Splits `<uuid>:<action>` into the id and one of [`LIFECYCLE_ACTIONS`].
///
/// # Errors
/// `InvalidArgument` when the segment has no known action or no valid id.
pub fn split_action(segment: &str) -> Result<(Uuid, &str), CanonicalError> {
    let invalid = |description: &str| {
        ElectionResourceError::invalid_argument()
            .with_field_violation("id", description, "INVALID_PATH")
            .create()
    };
    let (id, action) = segment
        .split_once(':')
        .ok_or_else(|| invalid("expected `<election id>:<action>`"))?;
    if !LIFECYCLE_ACTIONS.contains(&action) {
        return Err(invalid(
            "the action must be schedule, unschedule, open, close or release",
        ));
    }
    let id = Uuid::parse_str(id).map_err(|_| invalid("the election id must be a UUID"))?;
    Ok((id, action))
}

#[cfg(test)]
#[path = "rest_tests.rs"]
mod rest_tests;
