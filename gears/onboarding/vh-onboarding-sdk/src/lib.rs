//! Onboarding contracts (DESIGN §6.5, §12; ADR-0018).
//!
//! * [`OnboardingApi`]: the public sign-up API, projected onto `/cf/onboarding/v1` by
//!   [`OnboardingApiRest`]. The sign-up routes are anonymous and rate-limited; Onboarding
//!   then acts through Account Management with its own service identity. Invitations and
//!   imports from GitHub are made by a signed-in tenant administrator, in the administrator's context.
//! * [`SelfSignupIdpV1`]: the identity-provider operations AM's IdP contract lacks
//!   (confirmation and set-password emails, whose token a sign-in is), implemented for
//!   Keycloak until they move into AM (DESIGN §17 item 5).
//!
//! Passwords, broker tokens and GitHub tokens are write-only: their `Debug` output is redacted and no
//! response carries them.

pub mod contract;
pub mod error;
pub mod gts;
pub mod idp;
pub mod models;
pub mod rest;

pub use contract::{OnboardingApi, onboarding_api_ir};
pub use error::{InvitationResourceError, SignupResourceError};
pub use idp::{GithubIdentity, SelfSignupIdpV1};
pub use rest::{OnboardingApiRest, onboarding_api_rest_http_binding};

#[cfg(feature = "rest-client")]
pub use rest::{OnboardingApiRestClient, OnboardingApiRestResolvingClient};
