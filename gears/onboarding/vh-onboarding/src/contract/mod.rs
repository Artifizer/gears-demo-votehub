//! The in-process implementation of [`OnboardingApi`].

use std::sync::Arc;

use async_trait::async_trait;
use toolkit_canonical_errors::CanonicalError;
use toolkit_security::SecurityContext;
use vh_onboarding_sdk::OnboardingApi;
use vh_onboarding_sdk::models::{NewSignup, SignupAccepted, SignupConfig, SocialSignup};

use crate::domain::SignupService;

/// [`OnboardingApi`] over the domain service. The caller's context is anonymous and
/// unused: Onboarding acts with its own service account.
pub struct OnboardingLocalClient {
    service: Arc<SignupService>,
}

impl OnboardingLocalClient {
    /// A client of `service`.
    #[must_use]
    pub fn new(service: Arc<SignupService>) -> Self {
        Self { service }
    }
}

#[async_trait]
impl OnboardingApi for OnboardingLocalClient {
    async fn create_signup(
        &self,
        _ctx: SecurityContext,
        signup: NewSignup,
    ) -> Result<SignupAccepted, CanonicalError> {
        self.service.create(&signup)
    }

    async fn complete_social_signup(
        &self,
        _ctx: SecurityContext,
        signup: SocialSignup,
    ) -> Result<SignupAccepted, CanonicalError> {
        self.service.complete_social(&signup).await
    }

    async fn get_signup_config(
        &self,
        _ctx: SecurityContext,
    ) -> Result<SignupConfig, CanonicalError> {
        Ok(self.service.signup_config())
    }
}
