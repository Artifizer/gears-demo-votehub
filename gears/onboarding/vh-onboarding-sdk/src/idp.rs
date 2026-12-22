//! `SelfSignupIdpV1`: identity-provider operations of sign-up and invitation that AM's
//! IdP contract does not offer (DESIGN §6.5, §17 item 5; docs/PLATFORM-GAPS.md PG-03).

use async_trait::async_trait;
use toolkit_canonical_errors::CanonicalError;
use uuid::Uuid;

use crate::models::SignedInIdentity;

/// A person at GitHub.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GithubIdentity {
    /// GitHub's number of the user; it survives a change of the username.
    pub id: u64,
    /// Username.
    pub login: String,
    /// Email GitHub shows.
    pub email: Option<String>,
}

/// The identity provider behind Onboarding (Keycloak today).
#[async_trait]
pub trait SelfSignupIdpV1: Send + Sync {
    /// The user an access token belongs to, as the identity provider reports it. The
    /// provider checks the token; a user signed in through GitHub or Google has no
    /// tenant yet.
    ///
    /// # Errors
    /// `Unauthenticated` for an invalid or expired token, `FailedPrecondition` when the
    /// deployment has no such provider, `ServiceUnavailable`.
    async fn identify(&self, access_token: &str) -> Result<SignedInIdentity, CanonicalError>;

    /// Mails the user a link that confirms the address.
    ///
    /// # Errors
    /// `ServiceUnavailable`.
    async fn send_verification_email(&self, user_id: Uuid) -> Result<(), CanonicalError>;

    /// Mails the user a link to choose a password, which also confirms the address.
    ///
    /// # Errors
    /// `ServiceUnavailable`.
    async fn send_password_setup_email(&self, user_id: Uuid) -> Result<(), CanonicalError>;

    /// Lists a user whom Account Management bound to a new organization among its users.
    /// AM's Keycloak plugin sets the user's tenant but leaves out the membership its own
    /// user list reads.
    ///
    /// # Errors
    /// `ServiceUnavailable`.
    async fn join_organization(&self, user_id: Uuid, tenant_id: Uuid)
    -> Result<(), CanonicalError>;

    /// Takes the user out of an organization whose sign-up failed, so that they can sign
    /// up again. A user of another organization, or of none, is left as they are.
    ///
    /// # Errors
    /// `ServiceUnavailable`.
    async fn leave_organization(
        &self,
        user_id: Uuid,
        tenant_id: Uuid,
    ) -> Result<(), CanonicalError>;

    /// The tenants of the users these people already are, in the same order: users with
    /// the GitHub account or the email. `None` for a person without a user or tenant.
    ///
    /// # Errors
    /// `ServiceUnavailable`.
    async fn tenants_of(
        &self,
        people: &[GithubIdentity],
    ) -> Result<Vec<Option<Uuid>>, CanonicalError>;

    /// Lets the GitHub account sign in as the user.
    ///
    /// # Errors
    /// `ServiceUnavailable`, also when the account belongs to another user.
    async fn link_github(
        &self,
        user_id: Uuid,
        identity: &GithubIdentity,
    ) -> Result<(), CanonicalError>;

    /// Marks the address as confirmed and the account as ready to sign in.
    ///
    /// # Errors
    /// `ServiceUnavailable`.
    async fn mark_verified(&self, user_id: Uuid) -> Result<(), CanonicalError>;
}
