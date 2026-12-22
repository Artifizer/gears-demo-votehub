//! `SelfSignupIdpV1`: identity-provider operations of sign-up and invitation that AM's
//! IdP contract does not offer (DESIGN §6.5, §17 item 5; docs/PLATFORM-GAPS.md PG-03).

use async_trait::async_trait;
use toolkit_canonical_errors::CanonicalError;
use uuid::Uuid;

use crate::models::SignedInIdentity;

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

    /// Marks the address as confirmed and the account as ready to sign in (demo data).
    ///
    /// # Errors
    /// `ServiceUnavailable`.
    async fn mark_verified(&self, user_id: Uuid) -> Result<(), CanonicalError>;
}
