//! REST projection of [`OnboardingApi`] under `/cf/onboarding/v1` (DESIGN §12). Every
//! route is `#[anonymous]`: it runs before the caller has an account.

use toolkit_canonical_errors::CanonicalError;
use toolkit_security::SecurityContext;

use crate::contract::OnboardingApi;
use crate::models::{NewSignup, SignupAccepted, SignupConfig, SocialSignup};

/// HTTP projection of [`OnboardingApi`].
#[toolkit::rest_contract(
    base_path = "/onboarding/v1",
    visibility = "exposed",
    require_full_coverage
)]
pub trait OnboardingApiRest: OnboardingApi {
    #[post("/signups")]
    #[anonymous]
    async fn create_signup(
        &self,
        ctx: SecurityContext,
        signup: NewSignup,
    ) -> Result<SignupAccepted, CanonicalError>;

    #[post("/signups/social")]
    #[anonymous]
    async fn complete_social_signup(
        &self,
        ctx: SecurityContext,
        signup: SocialSignup,
    ) -> Result<SignupAccepted, CanonicalError>;

    #[get("/config")]
    #[anonymous]
    #[retryable]
    async fn get_signup_config(&self, ctx: SecurityContext)
    -> Result<SignupConfig, CanonicalError>;
}
