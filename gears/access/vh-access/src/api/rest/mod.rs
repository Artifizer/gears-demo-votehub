//! REST routes of Access: generated from
//! [`vh_access_sdk::AccessApiRest`] (`/cf/access/v1`), so the routes, their `OpenAPI`
//! description and the generated client come from one declaration.

use std::sync::Arc;

use axum::Router;
use toolkit::api::OpenApiRegistry;
use vh_access_sdk::AccessApi;

/// Registers every route of the contract on `router`.
pub fn register_routes(
    router: Router,
    openapi: &dyn OpenApiRegistry,
    service: Arc<dyn AccessApi>,
) -> Router {
    vh_access_sdk::rest::register_access_api_rest_routes(router, openapi, service)
}
