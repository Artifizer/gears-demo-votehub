//! `OnboardingApi`: public self-service sign-up.
//!
//! The routes are anonymous: no PEP call is made; abuse is bounded by rate limits per IP
//! and email (ADR-0018). Onboarding acts on Account Management, RBAC and Licensing with
//! its own service account, never with the caller's context.

use toolkit_canonical_errors::CanonicalError;
use toolkit_security::SecurityContext;

use crate::models::{NewSignup, SignupAccepted, SignupConfig, SocialSignup};

/// Onboarding: sign-up with email and password, social completion, page config.
#[toolkit::contract(gear = "onboarding", version = "v1")]
pub trait OnboardingApi: Send + Sync {
    /// Creates an organization and its first user (tenant admin, election manager,
    /// voter) on the free plan; the user confirms the email before signing in.
    ///
    /// # Errors
    /// `InvalidArgument`, `AlreadyExists` (email), `FailedPrecondition` (sign-up off),
    /// `ResourceExhausted` (rate limit), `Unimplemented`.
    #[idempotency(NonIdempotentWrite)]
    async fn create_signup(
        &self,
        ctx: SecurityContext,
        signup: NewSignup,
    ) -> Result<SignupAccepted, CanonicalError>;

    /// Completes a first social sign-in: organization and user from the broker token,
    /// identity linked.
    ///
    /// # Errors
    /// `Unauthenticated` (token), `InvalidArgument`, `FailedPrecondition` (sign-up off),
    /// `ResourceExhausted`, `Unimplemented`.
    #[idempotency(NonIdempotentWrite)]
    async fn complete_social_signup(
        &self,
        ctx: SecurityContext,
        signup: SocialSignup,
    ) -> Result<SignupAccepted, CanonicalError>;

    /// Whether sign-up is on and which social providers are enabled.
    ///
    /// # Errors
    /// None in practice.
    #[idempotency(SafeRead)]
    async fn get_signup_config(&self, ctx: SecurityContext)
    -> Result<SignupConfig, CanonicalError>;
}
