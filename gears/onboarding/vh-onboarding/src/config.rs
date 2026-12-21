//! Configuration of the Onboarding gear (`gears.onboarding.config`).

use serde::Deserialize;

/// Onboarding settings (docs/arch/users-and-groups.md). The AM service-account
/// credential is a `CredStore` reference added with the implementation (phase 6), never
/// the secret.
#[derive(Debug, Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct OnboardingConfig {
    /// Whether the public sign-up routes accept sign-ups.
    pub allow_self_registration: bool,
    /// Keycloak identity-provider aliases offered on the sign-up page.
    pub social_providers: Vec<String>,
}

impl Default for OnboardingConfig {
    fn default() -> Self {
        Self {
            allow_self_registration: true,
            social_providers: Vec::new(),
        }
    }
}
