//! The Onboarding gear: registration, wiring and REST routes.

use std::sync::{Arc, OnceLock};
use std::time::Duration;

use anyhow::Context;
use async_trait::async_trait;
use authz_resolver_sdk::PolicyEnforcer;
use axum::Router;
use tokio_util::sync::CancellationToken;
use toolkit::api::OpenApiRegistry;
use toolkit::lifecycle::ReadySignal;
use toolkit::{Gear, GearCtx, RestApiCapability};
use toolkit_contract::policy::PolicyStack;
use vh_onboarding_sdk::{OnboardingApi, SelfSignupIdpV1};

use crate::config::OnboardingConfig;
use crate::contract::OnboardingLocalClient;
use crate::demo_data::DemoData;
use crate::domain::demo;
use crate::domain::limiter::RateLimiter;
use crate::domain::{GithubImports, Platform, SignupService};
use crate::infra::github::GithubApi;
use crate::infra::keycloak::{KeycloakSelfSignup, NoIdentityProvider};
use crate::infra::platform::HubPlatform;

/// Onboarding.
///
/// * `gts_publication`: publishes the documents of [`crate::gts`] before any `init`.
/// * `provides`: registers [`OnboardingApi`] in the `ClientHub` and serves it over REST
///   (`/cf/onboarding/v1`), the sign-up routes anonymously.
/// * `lifecycle`: loads the demo data once the platform gears run.
#[toolkit::gear(
    name = "onboarding",
    deps = [account_management, resource_group],
    capabilities = [rest, stateful],
    lifecycle(entry = "serve", stop_timeout = "10s", await_ready),
    gts_publication(entities = crate::gts::documents),
)]
#[toolkit::provides(
    contract = vh_onboarding_sdk::OnboardingApi,
    local = Self::build_local,
    transports = [local, rest],
)]
#[toolkit::consumes(contract = authz_resolver_sdk::AuthZResolverApi, from = "authz-resolver")]
#[toolkit::consumes(contract = vh_access_sdk::AccessApi, from = "access")]
#[toolkit::consumes(contract = vh_licensing_sdk::LicensingApi, from = "licensing")]
#[toolkit::consumes(contract = vh_elections_sdk::ElectionsApi, from = "elections")]
#[toolkit::consumes(contract = vh_ballot_box_sdk::BallotBoxApi, from = "ballot-box")]
#[derive(Default)]
pub struct Onboarding {
    demo: OnceLock<DemoLoader>,
}

/// Demo data attempts, half a second apart: a minute for the platform to come up.
const DEMO_ATTEMPTS: u32 = 120;
const DEMO_RETRY: Duration = Duration::from_millis(500);

struct DemoLoader {
    data: DemoData,
    config: OnboardingConfig,
    platform: Arc<dyn Platform>,
    idp: Arc<dyn SelfSignupIdpV1>,
}

impl DemoLoader {
    /// Loads the data, again while Account Management and the identity provider are
    /// still starting. Every attempt continues where the last one stopped.
    async fn run(&self) -> anyhow::Result<()> {
        let mut attempt = 1;
        loop {
            let loaded = demo::load(&self.data, &self.config, &self.platform, &self.idp).await;
            match loaded {
                Ok(()) => return Ok(()),
                Err(err) if attempt < DEMO_ATTEMPTS => {
                    tracing::debug!(
                        attempt,
                        error = format!("{err:#}"),
                        "demo data not loaded yet"
                    );
                    attempt += 1;
                    tokio::time::sleep(DEMO_RETRY).await;
                }
                Err(err) => return Err(err.context("demo data")),
            }
        }
    }
}

fn identity_provider(config: &OnboardingConfig) -> anyhow::Result<Arc<dyn SelfSignupIdpV1>> {
    Ok(match &config.keycloak {
        Some(keycloak) => Arc::new(KeycloakSelfSignup::new(keycloak.clone())?),
        None => Arc::new(NoIdentityProvider),
    })
}

impl Onboarding {
    /// The local [`OnboardingApi`] with the gear's configuration.
    fn build_local(
        ctx: &GearCtx,
        _policies: Arc<PolicyStack>,
    ) -> anyhow::Result<Arc<dyn OnboardingApi>> {
        let config: OnboardingConfig = ctx.config_expanded_or_default()?;
        config.validate()?;
        let idp = identity_provider(&config)?;
        let platform: Arc<dyn Platform> = Arc::new(HubPlatform(ctx.client_hub()));
        let directory = Arc::new(GithubApi::new(config.github_api_url.clone())?);
        let github_sign_in = config.social_providers.iter().any(|p| p == "github");
        let service = Arc::new(SignupService::new(
            config,
            PolicyEnforcer::from_hub(ctx.client_hub()),
            Arc::clone(&idp),
            Arc::clone(&platform),
        ));
        let github = Arc::new(GithubImports::new(
            Arc::clone(&service),
            directory,
            idp,
            platform,
            github_sign_in,
        ));
        Ok(Arc::new(OnboardingLocalClient::new(service, github)))
    }

    /// Loads the demo data, then waits for the shutdown. The server is ready only after
    /// the data is there.
    async fn serve(
        self: Arc<Self>,
        cancel: CancellationToken,
        ready: ReadySignal,
    ) -> anyhow::Result<()> {
        if let Some(loader) = self.demo.get() {
            tokio::select! {
                () = cancel.cancelled() => return Ok(()),
                loaded = loader.run() => loaded?,
            }
        }
        ready.notify();
        cancel.cancelled().await;
        Ok(())
    }
}

#[async_trait]
impl Gear for Onboarding {
    async fn init(&self, ctx: &GearCtx) -> anyhow::Result<()> {
        self.wire_onboarding_api(ctx).await?;
        let config: OnboardingConfig = ctx.config_expanded_or_default()?;
        if let Some(path) = &config.demo_data {
            let text = std::fs::read_to_string(path)
                .with_context(|| format!("onboarding.demo_data: {}", path.display()))?;
            let data = serde_json::from_str(&text)
                .with_context(|| format!("onboarding.demo_data: {}", path.display()))?;
            let idp = identity_provider(&config)?;
            let loader = DemoLoader {
                data,
                config,
                platform: Arc::new(HubPlatform(ctx.client_hub())),
                idp,
            };
            anyhow::ensure!(
                self.demo.set(loader).is_ok(),
                "onboarding initialized twice"
            );
        }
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
        let config: OnboardingConfig = ctx.config_expanded_or_default()?;
        let service = ctx.client_hub().get::<dyn OnboardingApi>()?;
        let limiter = Arc::new(RateLimiter::new(config.signups_per_ip_per_hour));
        Ok(crate::api::rest::register_routes(
            router, openapi, service, limiter,
        ))
    }
}
