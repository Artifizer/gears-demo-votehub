//! REST routes of Results Engine: generated from
//! [`vh_results_sdk::ResultsApiRest`] (`/cf/results/v1`), so the routes, their `OpenAPI`
//! description and the generated client come from one declaration.

use std::sync::Arc;

use axum::Router;
use toolkit::api::OpenApiRegistry;
use vh_results_sdk::ResultsApi;

/// Registers every route of the contract on `router`.
pub fn register_routes(
    router: Router,
    openapi: &dyn OpenApiRegistry,
    service: Arc<dyn ResultsApi>,
) -> Router {
    vh_results_sdk::rest::register_results_api_rest_routes(router, openapi, service)
}
