//! REST projection of [`OnboardingApi`] under `/cf/onboarding/v1` (DESIGN §12). The
//! sign-up routes are `#[anonymous]`: they run before the caller has an organization.

use toolkit_canonical_errors::CanonicalError;
use toolkit_security::SecurityContext;
use uuid::Uuid;

use crate::contract::OnboardingApi;
use crate::models::{
    GithubImport, GithubInvitations, Invitation, NewGithubImport, NewGithubInvitations,
    NewInvitation, NewSignup, SignupAccepted, SignupConfig, SocialSignup,
};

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

    #[post("/invitations")]
    async fn invite_user(
        &self,
        ctx: SecurityContext,
        invitation: NewInvitation,
    ) -> Result<Invitation, CanonicalError>;

    #[post("/github-imports")]
    async fn create_github_import(
        &self,
        ctx: SecurityContext,
        import: NewGithubImport,
    ) -> Result<GithubImport, CanonicalError>;

    #[post("/github-imports/{import_id}/invitations")]
    async fn invite_github_members(
        &self,
        ctx: SecurityContext,
        import_id: Uuid,
        invitations: NewGithubInvitations,
    ) -> Result<GithubInvitations, CanonicalError>;
}
