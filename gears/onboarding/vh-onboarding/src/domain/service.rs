//! The sign-up service.
//!
//! The routes are anonymous, so no PEP call is made (docs/arch/authorization.md §4).
//! Phase 5 validates requests and serves the page configuration; the provisioning saga
//! of DESIGN §6.5 (AM tenant and user, role assignments, licence, compensation) arrives
//! in phase 6 and answers `Unimplemented` until then.

use std::sync::Arc;

use toolkit_canonical_errors::CanonicalError;
use vh_onboarding_sdk::models::{NewSignup, SignupAccepted, SignupConfig, SocialSignup};
use vh_onboarding_sdk::{SelfSignupIdpV1, SignupResourceError};

use crate::config::OnboardingConfig;
use toolkit_macros::domain_model;

/// Shortest accepted password (Keycloak's realm policy may ask for more).
pub const MIN_PASSWORD_CHARS: usize = 8;
/// Longest organization name.
pub const MAX_ORGANIZATION_CHARS: usize = 120;

/// Onboarding operations behind [`vh_onboarding_sdk::OnboardingApi`].
#[domain_model]
pub struct SignupService {
    config: OnboardingConfig,
    idp: Arc<dyn SelfSignupIdpV1>,
}

impl SignupService {
    /// A service with `config`, completing social sign-ups through `idp`.
    #[must_use]
    pub fn new(config: OnboardingConfig, idp: Arc<dyn SelfSignupIdpV1>) -> Self {
        Self { config, idp }
    }

    /// See [`vh_onboarding_sdk::OnboardingApi::get_signup_config`].
    #[must_use]
    pub fn signup_config(&self) -> SignupConfig {
        SignupConfig {
            self_registration: self.config.allow_self_registration,
            social_providers: if self.config.allow_self_registration {
                self.config.social_providers.clone()
            } else {
                Vec::new()
            },
        }
    }

    /// See [`vh_onboarding_sdk::OnboardingApi::create_signup`].
    ///
    /// # Errors
    /// `FailedPrecondition` when sign-up is off, `InvalidArgument`; `Unimplemented`
    /// until phase 6.
    pub fn create(&self, signup: &NewSignup) -> Result<SignupAccepted, CanonicalError> {
        self.ensure_enabled()?;
        let mut violations = Vec::new();
        if !looks_like_email(&signup.email) {
            violations.push((
                "email",
                "a valid email address is required",
                "INVALID_EMAIL",
            ));
        }
        if signup.name.trim().is_empty() {
            violations.push(("name", "a name is required", "REQUIRED"));
        }
        organization_violation(&signup.organization, &mut violations);
        if signup.password.chars().count() < MIN_PASSWORD_CHARS {
            violations.push(("password", "at least 8 characters", "PASSWORD_TOO_SHORT"));
        }
        reject(&violations)?;
        Err(unimplemented())
    }

    /// See [`vh_onboarding_sdk::OnboardingApi::complete_social_signup`].
    ///
    /// # Errors
    /// `FailedPrecondition` when sign-up is off, `InvalidArgument`, the IdP's errors;
    /// `Unimplemented` until phase 6.
    pub async fn complete_social(
        &self,
        signup: &SocialSignup,
    ) -> Result<SignupAccepted, CanonicalError> {
        self.ensure_enabled()?;
        let mut violations = Vec::new();
        if signup.token.is_empty() {
            violations.push(("token", "the broker token is required", "REQUIRED"));
        }
        organization_violation(&signup.organization, &mut violations);
        reject(&violations)?;
        let _identity = self.idp.read_broker_token(&signup.token).await?;
        Err(unimplemented())
    }

    fn ensure_enabled(&self) -> Result<(), CanonicalError> {
        if self.config.allow_self_registration {
            Ok(())
        } else {
            Err(SignupResourceError::failed_precondition()
                .with_precondition_violation(
                    "allow_self_registration",
                    "self-registration is switched off in this deployment",
                    "SIGNUP_DISABLED",
                )
                .create())
        }
    }
}

fn looks_like_email(email: &str) -> bool {
    let Some((local, domain)) = email.trim().split_once('@') else {
        return false;
    };
    !local.is_empty() && domain.contains('.') && !domain.starts_with('.') && !domain.ends_with('.')
}

fn organization_violation(
    organization: &str,
    violations: &mut Vec<(&'static str, &'static str, &'static str)>,
) {
    let chars = organization.trim().chars().count();
    if chars == 0 || chars > MAX_ORGANIZATION_CHARS {
        violations.push((
            "organization",
            "an organization name of 1 to 120 characters is required",
            "INVALID_ORGANIZATION",
        ));
    }
}

fn reject(violations: &[(&'static str, &'static str, &'static str)]) -> Result<(), CanonicalError> {
    let Some(((field, description, reason), rest)) = violations.split_first() else {
        return Ok(());
    };
    let mut builder =
        SignupResourceError::invalid_argument().with_field_violation(*field, *description, *reason);
    for (field, description, reason) in rest {
        builder = builder.with_field_violation(*field, *description, *reason);
    }
    Err(builder.create())
}

fn unimplemented() -> CanonicalError {
    SignupResourceError::unimplemented("sign-up provisioning is implemented in phase 6").create()
}

#[cfg(test)]
#[path = "service_tests.rs"]
mod service_tests;
