//! The Onboarding gear: registration, wiring and REST routes.

use std::sync::Arc;

use async_trait::async_trait;
use axum::Router;
use toolkit::api::OpenApiRegistry;
use toolkit::{Gear, GearCtx, RestApiCapability};
use toolkit_contract::policy::PolicyStack;
use vh_onboarding_sdk::OnboardingApi;

use crate::config::OnboardingConfig;
use crate::contract::OnboardingLocalClient;
use crate::domain::SignupService;
use crate::infra::keycloak::KeycloakSelfSignup;

/// Onboarding.
///
/// * `gts_publication`: publishes the documents of [`crate::gts`] before any `init`.
/// * `provides`: registers [`OnboardingApi`] in the `ClientHub` and serves it over REST
///   (`/cf/onboarding/v1`), anonymously.
#[toolkit::gear(
    name = "onboarding",
    capabilities = [rest],
    gts_publication(entities = crate::gts::documents),
)]
#[toolkit::provides(
    contract = vh_onboarding_sdk::OnboardingApi,
    local = Self::build_local,
    transports = [local, rest],
)]
#[derive(Default)]
pub struct Onboarding;

impl Onboarding {
    /// The local [`OnboardingApi`] with the gear's configuration.
    fn build_local(
        ctx: &GearCtx,
        _policies: Arc<PolicyStack>,
    ) -> anyhow::Result<Arc<dyn OnboardingApi>> {
        let config: OnboardingConfig = ctx.config_or_default()?;
        Ok(Arc::new(OnboardingLocalClient::new(Arc::new(
            SignupService::new(config, Arc::new(KeycloakSelfSignup)),
        ))))
    }
}

#[async_trait]
impl Gear for Onboarding {
    async fn init(&self, ctx: &GearCtx) -> anyhow::Result<()> {
        self.wire_onboarding_api(ctx).await?;
        tracing::info!("onboarding initialized");
        Ok(())
    }
}

impl RestApiCapability for Onboarding {
    fn register_rest(
        &self,
        ctx: &GearCtx,
        router: Router,
        openapi: &dyn OpenApiRegistry,
    ) -> anyhow::Result<Router> {
        let service = ctx.client_hub().get::<dyn OnboardingApi>()?;
        Ok(crate::api::rest::register_routes(router, openapi, service))
    }
}
