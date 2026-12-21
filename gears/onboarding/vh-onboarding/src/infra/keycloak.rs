//! [`SelfSignupIdpV1`] for Keycloak. Phase 5 declares it; phase 6 implements it with the
//! Keycloak admin API (users with `emailVerified: true` and no credentials, federated
//! identity links) and token checks against the realm's keys.

use async_trait::async_trait;
use toolkit_canonical_errors::CanonicalError;
use uuid::Uuid;
use vh_onboarding_sdk::models::{BrokeredIdentity, VerifiedUser};
use vh_onboarding_sdk::{SelfSignupIdpV1, SignupResourceError};

/// Keycloak behind [`SelfSignupIdpV1`].
#[derive(Debug, Default, Clone, Copy)]
pub struct KeycloakSelfSignup;

fn unimplemented(operation: &str) -> CanonicalError {
    SignupResourceError::unimplemented(format!("Keycloak {operation} is implemented in phase 6"))
        .create()
}

#[async_trait]
impl SelfSignupIdpV1 for KeycloakSelfSignup {
    async fn read_broker_token(&self, _token: &str) -> Result<BrokeredIdentity, CanonicalError> {
        Err(unimplemented("broker token check"))
    }

    async fn create_verified_user(&self, _user: VerifiedUser) -> Result<Uuid, CanonicalError> {
        Err(unimplemented("verified user creation"))
    }

    async fn link_identity(
        &self,
        _user_id: Uuid,
        _identity: &BrokeredIdentity,
    ) -> Result<(), CanonicalError> {
        Err(unimplemented("identity link"))
    }
}
