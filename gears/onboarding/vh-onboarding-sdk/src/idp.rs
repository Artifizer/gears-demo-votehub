//! `SelfSignupIdpV1`: identity-provider operations of self-service sign-up that AM's IdP
//! contract does not offer (DESIGN §6.5, §17 item 5; docs/PLATFORM-GAPS.md PG-03).

use async_trait::async_trait;
use toolkit_canonical_errors::CanonicalError;
use uuid::Uuid;

use crate::models::{BrokeredIdentity, VerifiedUser};

/// The identity provider behind Onboarding (Keycloak today).
#[async_trait]
pub trait SelfSignupIdpV1: Send + Sync {
    /// Reads and checks a first-broker-login token (signature, audience, expiry).
    ///
    /// # Errors
    /// `Unauthenticated` for an invalid or expired token.
    async fn read_broker_token(&self, token: &str) -> Result<BrokeredIdentity, CanonicalError>;

    /// Creates a user with a verified email and no password in the tenant; returns the
    /// user id.
    ///
    /// # Errors
    /// `AlreadyExists` for a known email, `ServiceUnavailable`.
    async fn create_verified_user(&self, user: VerifiedUser) -> Result<Uuid, CanonicalError>;

    /// Links the brokered identity to the user, so the provider signs them in.
    ///
    /// # Errors
    /// `AlreadyExists` when the identity is linked to another user, `ServiceUnavailable`.
    async fn link_identity(
        &self,
        user_id: Uuid,
        identity: &BrokeredIdentity,
    ) -> Result<(), CanonicalError>;
}
