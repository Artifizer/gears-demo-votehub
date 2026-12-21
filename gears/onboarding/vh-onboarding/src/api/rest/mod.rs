//! REST routes of Onboarding: generated from
//! [`vh_onboarding_sdk::OnboardingApiRest`] (`/cf/onboarding/v1`), so the routes, their
//! `OpenAPI` description and the generated client come from one declaration. A limit per
//! client address guards the anonymous sign-up routes (ADR-0018).

use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;
use std::time::Instant;

use axum::Router;
use axum::extract::{ConnectInfo, Request, State};
use axum::http::Method;
use axum::middleware::{Next, from_fn_with_state};
use axum::response::{IntoResponse, Response};
use toolkit::api::OpenApiRegistry;
use vh_onboarding_sdk::OnboardingApi;

use crate::domain::limiter::RateLimiter;
use crate::domain::service::too_many_signups;

/// Registers every route of the contract on `router`.
pub fn register_routes(
    router: Router,
    openapi: &dyn OpenApiRegistry,
    service: Arc<dyn OnboardingApi>,
    signups_per_ip: Arc<RateLimiter>,
) -> Router {
    let onboarding = vh_onboarding_sdk::rest::register_onboarding_api_rest_routes(
        Router::new(),
        openapi,
        service,
    )
    .layer(from_fn_with_state(signups_per_ip, limit_signups));
    router.merge(onboarding)
}

/// Counts sign-up attempts of the connection's peer address. Forwarding headers are not
/// trusted: a client can write anything into them. Behind a reverse proxy all clients
/// share the proxy's address, and the limit becomes one for the deployment.
async fn limit_signups(
    State(limiter): State<Arc<RateLimiter>>,
    request: Request,
    next: Next,
) -> Response {
    if request.method() == Method::POST && request.uri().path().contains("/signups") {
        let peer: Option<IpAddr> = request
            .extensions()
            .get::<ConnectInfo<SocketAddr>>()
            .map(|info| info.0.ip());
        let key = peer.map_or_else(|| "unknown".to_owned(), |ip| ip.to_string());
        if !limiter.admit(&key, Instant::now()) {
            return too_many_signups().into_response();
        }
    }
    next.run(request).await
}
