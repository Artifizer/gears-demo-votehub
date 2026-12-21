//! REST routes of Licensing: generated from
//! [`vh_licensing_sdk::LicensingApiRest`] (`/cf/licensing/v1`), so the routes, their `OpenAPI`
//! description and the generated client come from one declaration.

use std::sync::Arc;

use axum::Router;
use toolkit::api::OpenApiRegistry;
use vh_licensing_sdk::LicensingApi;

/// Registers every route of the contract on `router`.
pub fn register_routes(
    router: Router,
    openapi: &dyn OpenApiRegistry,
    service: Arc<dyn LicensingApi>,
) -> Router {
    vh_licensing_sdk::rest::register_licensing_api_rest_routes(router, openapi, service)
}
