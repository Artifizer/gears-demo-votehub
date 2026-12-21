//! REST routes of Product Admin: generated from
//! [`vh_product_admin_sdk::ProductAdminApiRest`] (`/cf/product-admin/v1`), so the routes, their `OpenAPI`
//! description and the generated client come from one declaration.

use std::sync::Arc;

use axum::Router;
use toolkit::api::OpenApiRegistry;
use vh_product_admin_sdk::ProductAdminApi;

/// Registers every route of the contract on `router`.
pub fn register_routes(
    router: Router,
    openapi: &dyn OpenApiRegistry,
    service: Arc<dyn ProductAdminApi>,
) -> Router {
    vh_product_admin_sdk::rest::register_product_admin_api_rest_routes(router, openapi, service)
}
