//! The in-process implementation of [`OnboardingApi`].

use std::sync::Arc;

use async_trait::async_trait;
use toolkit_canonical_errors::CanonicalError;
use toolkit_security::SecurityContext;
use vh_onboarding_sdk::OnboardingApi;
use vh_onboarding_sdk::models::{
    Invitation, NewInvitation, NewSignup, SignupAccepted, SignupConfig, SocialSignup,
};

use crate::domain::SignupService;

/// [`OnboardingApi`] over the domain service. The sign-up methods ignore
/// the anonymous caller's context: Onboarding acts with its own service identity.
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

/// Runs `work` to its end, also when the caller goes away: a closed tab or a request
/// timeout drops the request's future, and with it the steps that undo a failed sign-up.
async fn to_the_end<T: Send + 'static>(
    work: impl Future<Output = Result<T, CanonicalError>> + Send + 'static,
) -> Result<T, CanonicalError> {
    tokio::spawn(work).await.unwrap_or_else(|err| {
        tracing::error!(error = %err, "a sign-up or invitation stopped");
        Err(CanonicalError::internal("the request could not be completed").create())
    })
}

#[async_trait]
impl OnboardingApi for OnboardingLocalClient {
    async fn create_signup(
        &self,
        _ctx: SecurityContext,
        signup: NewSignup,
    ) -> Result<SignupAccepted, CanonicalError> {
        let service = Arc::clone(&self.service);
        to_the_end(async move { service.create(&signup).await }).await
    }

    async fn complete_social_signup(
        &self,
        _ctx: SecurityContext,
        signup: SocialSignup,
    ) -> Result<SignupAccepted, CanonicalError> {
        let service = Arc::clone(&self.service);
        to_the_end(async move { service.complete_social(&signup).await }).await
    }

    async fn get_signup_config(
        &self,
        _ctx: SecurityContext,
    ) -> Result<SignupConfig, CanonicalError> {
        Ok(self.service.signup_config())
    }

    async fn invite_user(
        &self,
        ctx: SecurityContext,
        invitation: NewInvitation,
    ) -> Result<Invitation, CanonicalError> {
        let service = Arc::clone(&self.service);
        to_the_end(async move { service.invite(&ctx, invitation).await }).await
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use tokio::sync::oneshot;

    use super::to_the_end;

    #[tokio::test]
    async fn the_work_outlives_its_caller() {
        let (finished, wait) = oneshot::channel();
        let call = to_the_end(async move {
            tokio::time::sleep(Duration::from_millis(50)).await;
            finished.send(()).unwrap();
            Ok(())
        });
        let gone = tokio::time::timeout(Duration::from_millis(5), call).await;
        assert!(gone.is_err());
        wait.await.unwrap();
    }
}
