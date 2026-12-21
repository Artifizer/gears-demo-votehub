//! Onboarding contracts (DESIGN §6.5, §12; ADR-0018).
//!
//! * [`OnboardingApi`]: the public sign-up API, projected onto `/cf/onboarding/v1` by
//!   [`OnboardingApiRest`]. Every route is anonymous and rate-limited; Onboarding then
//!   acts through Account Management with its own service account.
//! * [`SelfSignupIdpV1`]: the two identity-provider operations AM's IdP contract lacks
//!   (create a user with a verified email and no password, link a brokered identity),
//!   implemented for Keycloak until they move into AM (DESIGN §17 item 5).
//!
//! Passwords and broker tokens are write-only: their `Debug` output is redacted and no
//! response carries them.

pub mod contract;
pub mod error;
pub mod gts;
pub mod idp;
pub mod models;
pub mod rest;

pub use contract::{OnboardingApi, onboarding_api_ir};
pub use error::SignupResourceError;
pub use idp::SelfSignupIdpV1;
pub use rest::{OnboardingApiRest, onboarding_api_rest_http_binding};

#[cfg(feature = "rest-client")]
pub use rest::{OnboardingApiRestClient, OnboardingApiRestResolvingClient};
