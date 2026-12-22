//! Configuration of the Onboarding gear (`gears.onboarding.config`).

use std::path::PathBuf;

use serde::Deserialize;
use toolkit_macros::ExpandVars;
use uuid::Uuid;

/// Onboarding settings (docs/arch/users-and-groups.md).
#[derive(Debug, Clone, Deserialize, ExpandVars)]
#[serde(default, deny_unknown_fields)]
pub struct OnboardingConfig {
    /// Whether the public sign-up routes accept sign-ups.
    pub allow_self_registration: bool,
    /// Keycloak identity-provider aliases offered for sign-in and sign-up.
    pub social_providers: Vec<String>,
    /// Root tenant: the parent of every new organization.
    pub root_tenant_id: Uuid,
    /// The service identity Onboarding acts with; `access.bootstrap_assignments` gives it
    /// `platform_operator` at the root tenant.
    pub service_subject_id: Uuid,
    /// Sign-ups accepted from one IP address per hour.
    pub signups_per_ip_per_hour: u32,
    /// Sign-ups accepted for one email address per hour.
    pub signups_per_email_per_hour: u32,
    /// Keycloak's admin API. Without it no email is sent and social sign-up is off
    /// (local development without Docker).
    #[expand_vars]
    pub keycloak: Option<KeycloakConfig>,
    /// GitHub's GraphQL API, which lists the members for an import.
    pub github_api_url: String,
    /// Demo organizations with their users, groups, roles, elections and ballots, created
    /// when the server starts (`config/demo-data.json`, `config/demo-world.json`); never
    /// set in production.
    pub demo_data: Option<PathBuf>,
}

/// The confidential client Onboarding uses for the operations of
/// [`vh_onboarding_sdk::SelfSignupIdpV1`]; its service account may manage users only.
#[derive(Clone, Deserialize, ExpandVars)]
#[serde(deny_unknown_fields)]
pub struct KeycloakConfig {
    /// Base URL, reachable from the server.
    pub base_url: String,
    /// Realm.
    pub realm: String,
    /// Client id.
    pub client_id: String,
    /// Client secret, as `${VARIABLE}`: the value comes from the environment.
    #[expand_vars]
    pub client_secret: String,
    /// The web app's client: links in emails return to it.
    pub web_client_id: String,
    /// Where an email link leads after its action; may be `${VARIABLE}`.
    #[expand_vars]
    pub web_url: String,
    /// The group above the groups of the tenants, as `tenant_facade.tenant_group_root` of
    /// the Keycloak plugin.
    #[serde(default = "default_tenant_group_root")]
    pub tenant_group_root: String,
}

fn default_tenant_group_root() -> String {
    "/tenants".to_owned()
}

impl std::fmt::Debug for KeycloakConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("KeycloakConfig")
            .field("base_url", &self.base_url)
            .field("realm", &self.realm)
            .field("client_id", &self.client_id)
            .field("client_secret", &"<redacted>")
            .field("web_client_id", &self.web_client_id)
            .field("web_url", &self.web_url)
            .field("tenant_group_root", &self.tenant_group_root)
            .finish()
    }
}

impl Default for OnboardingConfig {
    fn default() -> Self {
        Self {
            allow_self_registration: true,
            social_providers: Vec::new(),
            root_tenant_id: Uuid::nil(),
            service_subject_id: Uuid::nil(),
            signups_per_ip_per_hour: 20,
            signups_per_email_per_hour: 5,
            keycloak: None,
            github_api_url: "https://api.github.com/graphql".to_owned(),
            demo_data: None,
        }
    }
}

impl OnboardingConfig {
    /// Checks the identifiers the saga cannot run without.
    ///
    /// # Errors
    /// The first missing setting.
    pub fn validate(&self) -> anyhow::Result<()> {
        anyhow::ensure!(
            !self.root_tenant_id.is_nil(),
            "onboarding.root_tenant_id is required"
        );
        anyhow::ensure!(
            !self.service_subject_id.is_nil(),
            "onboarding.service_subject_id is required"
        );
        Ok(())
    }
}
