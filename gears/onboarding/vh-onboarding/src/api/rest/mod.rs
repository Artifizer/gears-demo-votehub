//! REST routes of Onboarding: generated from
//! [`vh_onboarding_sdk::OnboardingApiRest`] (`/cf/onboarding/v1`), so the routes, their `OpenAPI`
//! description and the generated client come from one declaration.

use std::sync::Arc;

use axum::Router;
use toolkit::api::OpenApiRegistry;
use vh_onboarding_sdk::OnboardingApi;

/// Registers every route of the contract on `router`.
pub fn register_routes(
    router: Router,
    openapi: &dyn OpenApiRegistry,
    service: Arc<dyn OnboardingApi>,
) -> Router {
    vh_onboarding_sdk::rest::register_onboarding_api_rest_routes(router, openapi, service)
}
