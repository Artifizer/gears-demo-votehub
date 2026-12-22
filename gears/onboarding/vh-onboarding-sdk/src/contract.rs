//! `OnboardingApi`: public self-service sign-up, and invitations.
//!
//! The sign-up routes are anonymous: no PEP call is made; abuse is bounded by rate limits
//! per IP and email (ADR-0018). They act on Account Management, Access and Licensing with
//! Onboarding's own service identity. An invitation is made in the caller's context.

use toolkit_canonical_errors::CanonicalError;
use toolkit_security::SecurityContext;
use uuid::Uuid;

use crate::models::{
    GithubImport, GithubInvitations, Invitation, NewGithubImport, NewGithubInvitations,
    NewInvitation, NewSignup, SignupAccepted, SignupConfig, SocialSignup,
};

/// Onboarding: sign-up with email and password, social completion, page config.
#[toolkit::contract(gear = "onboarding", version = "v1")]
pub trait OnboardingApi: Send + Sync {
    /// Creates an organization and its first user (tenant admin, election manager,
    /// voter) on the free plan; the user confirms the email before signing in.
    ///
    /// # Errors
    /// `InvalidArgument`, `AlreadyExists` (email), `FailedPrecondition` (sign-up off),
    /// `ResourceExhausted` (rate limit), `ServiceUnavailable`.
    #[idempotency(NonIdempotentWrite)]
    async fn create_signup(
        &self,
        ctx: SecurityContext,
        signup: NewSignup,
    ) -> Result<SignupAccepted, CanonicalError>;

    /// Completes a first social sign-in: creates the organization and makes the
    /// signed-in user its administrator.
    ///
    /// # Errors
    /// `Unauthenticated` (token), `InvalidArgument`, `FailedPrecondition` (sign-up off),
    /// `AlreadyExists` (the user has an organization), `ResourceExhausted`,
    /// `ServiceUnavailable`.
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

    /// Creates a user in a tenant the caller administers, assigns the roles and mails a
    /// set-password link. PEP: invitation `create` in the tenant, then the platform's
    /// own checks on the user and the assignments.
    ///
    /// # Errors
    /// `InvalidArgument`, `AlreadyExists` (email), `PermissionDenied`,
    /// `ServiceUnavailable`.
    #[idempotency(NonIdempotentWrite)]
    async fn invite_user(
        &self,
        ctx: SecurityContext,
        invitation: NewInvitation,
    ) -> Result<Invitation, CanonicalError>;

    /// Lists the members of a GitHub organization or team and says who is not a user yet.
    /// PEP: invitation `create` in the tenant.
    ///
    /// # Errors
    /// `InvalidArgument` (organization, team, or a token GitHub refuses),
    /// `PermissionDenied`, `ResourceExhausted` (GitHub's limit), `ServiceUnavailable`.
    #[idempotency(NonIdempotentWrite)]
    async fn create_github_import(
        &self,
        ctx: SecurityContext,
        import: NewGithubImport,
    ) -> Result<GithubImport, CanonicalError>;

    /// Invites members of an import, as [`Self::invite_user`] does, and connects their
    /// GitHub accounts where the invitation goes to the email GitHub shows. One refused
    /// person does not stop the others.
    ///
    /// # Errors
    /// `NotFound` (unknown, expired or somebody else's import), `InvalidArgument`,
    /// `PermissionDenied`.
    #[idempotency(NonIdempotentWrite)]
    async fn invite_github_members(
        &self,
        ctx: SecurityContext,
        import_id: Uuid,
        invitations: NewGithubInvitations,
    ) -> Result<GithubInvitations, CanonicalError>;
}
