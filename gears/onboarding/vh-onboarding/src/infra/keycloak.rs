//! [`SelfSignupIdpV1`] for Keycloak: its userinfo endpoint tells whose an access token
//! is, its admin API sends the emails. [`NoIdentityProvider`] stands in where no
//! Keycloak runs.

use std::collections::HashMap;

use async_trait::async_trait;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value, json};
use toolkit_canonical_errors::CanonicalError;
use toolkit_http::{HttpClient, HttpResponse};
use uuid::Uuid;
use vh_onboarding_sdk::models::SignedInIdentity;
use vh_onboarding_sdk::{SelfSignupIdpV1, SignupResourceError};

use crate::config::KeycloakConfig;

/// Keycloak behind [`SelfSignupIdpV1`].
pub struct KeycloakSelfSignup {
    config: KeycloakConfig,
    http: HttpClient,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Refusal {
    error_message: String,
}

#[derive(Deserialize)]
struct Token {
    access_token: String,
}

#[derive(Deserialize)]
struct Group {
    id: Uuid,
}

#[derive(Deserialize)]
struct UserInfo {
    sub: Uuid,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct UserRepresentation {
    #[serde(default)]
    email: String,
    #[serde(default)]
    email_verified: bool,
    #[serde(default)]
    attributes: HashMap<String, Vec<String>>,
}

impl KeycloakSelfSignup {
    /// A client of the realm in `config`.
    ///
    /// # Errors
    /// The HTTP client cannot be built.
    pub fn new(mut config: KeycloakConfig) -> anyhow::Result<Self> {
        while config.base_url.ends_with('/') {
            config.base_url.pop();
        }
        Ok(Self {
            config,
            http: HttpClient::new()?,
        })
    }

    fn realm_url(&self, path: &str) -> String {
        format!(
            "{}/realms/{}/{path}",
            self.config.base_url, self.config.realm
        )
    }

    fn user_url(&self, user_id: Uuid) -> String {
        format!(
            "{}/admin/realms/{}/users/{user_id}",
            self.config.base_url, self.config.realm
        )
    }

    /// A token of the gear's service account. Sign-ups are rare, so it is not cached.
    async fn admin_token(&self) -> Result<String, CanonicalError> {
        let response = self
            .http
            .post(&self.realm_url("protocol/openid-connect/token"))
            .form(&[
                ("grant_type", "client_credentials"),
                ("client_id", &self.config.client_id),
                ("client_secret", &self.config.client_secret),
            ])
            .map_err(|err| unavailable("token request", &err))?
            .send()
            .await
            .map_err(|err| unavailable("token request", &err))?;
        let token: Token = accepted("token request", response)
            .await?
            .json()
            .await
            .map_err(|err| unavailable("token request", &err))?;
        Ok(token.access_token)
    }

    async fn user<T: DeserializeOwned>(
        &self,
        token: &str,
        user_id: Uuid,
    ) -> Result<T, CanonicalError> {
        let response = self
            .http
            .get(&self.user_url(user_id))
            .bearer_auth(token)
            .send()
            .await
            .map_err(|err| unavailable("user lookup", &err))?;
        accepted("user lookup", response)
            .await?
            .json()
            .await
            .map_err(|err| unavailable("user lookup", &err))
    }

    /// Changes a user; `change` says whether there is anything to store. Keycloak's update
    /// drops attributes left out of the body, so the whole user is sent back.
    async fn update_user(
        &self,
        user_id: Uuid,
        change: impl FnOnce(&mut Map<String, Value>) -> bool + Send,
    ) -> Result<(), CanonicalError> {
        let token = self.admin_token().await?;
        let mut user: Map<String, Value> = self.user(&token, user_id).await?;
        if !change(&mut user) {
            return Ok(());
        }
        let response = self
            .http
            .put(&self.user_url(user_id))
            .bearer_auth(&token)
            .json(&user)
            .map_err(|err| unavailable("user update", &err))?
            .send()
            .await
            .map_err(|err| unavailable("user update", &err))?;
        accepted("user update", response).await.map(drop)
    }

    /// Mails a link that runs `actions`, then leads back to the web app.
    async fn send_actions(&self, user_id: Uuid, actions: &[&str]) -> Result<(), CanonicalError> {
        let token = self.admin_token().await?;
        let url = format!(
            "{}/execute-actions-email?client_id={}&redirect_uri={}",
            self.user_url(user_id),
            encode(&self.config.web_client_id),
            encode(&self.config.web_url),
        );
        let response = self
            .http
            .put(&url)
            .bearer_auth(&token)
            .json(&actions)
            .map_err(|err| unavailable("email", &err))?
            .send()
            .await
            .map_err(|err| unavailable("email", &err))?;
        accepted("email", response).await.map(drop)
    }
}

#[async_trait]
impl SelfSignupIdpV1 for KeycloakSelfSignup {
    async fn identify(&self, access_token: &str) -> Result<SignedInIdentity, CanonicalError> {
        let response = self
            .http
            .get(&self.realm_url("protocol/openid-connect/userinfo"))
            .bearer_auth(access_token)
            .send()
            .await
            .map_err(|err| unavailable("userinfo", &err))?;
        if response.status().is_client_error() {
            return Err(CanonicalError::unauthenticated()
                .with_reason("INVALID_TOKEN")
                .create());
        }
        let info: UserInfo = accepted("userinfo", response)
            .await?
            .json()
            .await
            .map_err(|err| unavailable("userinfo", &err))?;
        // The stored user, not the token's claims: a tenant bound since the token was
        // issued must count.
        let user: UserRepresentation = self.user(&self.admin_token().await?, info.sub).await?;
        let tenant_id = match user.attributes.get("tenant_id").and_then(|v| v.first()) {
            None => None,
            Some(text) => Some(Uuid::parse_str(text).map_err(|err| {
                tracing::error!(user_id = %info.sub, error = %err, "malformed tenant_id attribute");
                CanonicalError::internal("the user's organization is unreadable").create()
            })?),
        };
        Ok(SignedInIdentity {
            user_id: info.sub,
            email: user.email,
            email_verified: user.email_verified,
            tenant_id,
        })
    }

    async fn send_verification_email(&self, user_id: Uuid) -> Result<(), CanonicalError> {
        self.send_actions(user_id, &["VERIFY_EMAIL"]).await
    }

    async fn send_password_setup_email(&self, user_id: Uuid) -> Result<(), CanonicalError> {
        // Following the link proves the address, so Keycloak confirms it as well.
        self.send_actions(user_id, &["UPDATE_PASSWORD", "VERIFY_EMAIL"])
            .await
    }

    async fn join_organization(
        &self,
        user_id: Uuid,
        tenant_id: Uuid,
    ) -> Result<(), CanonicalError> {
        let token = self.admin_token().await?;
        let url = format!(
            "{}/admin/realms/{}/group-by-path/{}/{tenant_id}",
            self.config.base_url,
            self.config.realm,
            self.config.tenant_group_root.trim_matches('/'),
        );
        let response = self
            .http
            .get(&url)
            .bearer_auth(&token)
            .send()
            .await
            .map_err(|err| unavailable("group lookup", &err))?;
        let group: Group = accepted("group lookup", response)
            .await?
            .json()
            .await
            .map_err(|err| unavailable("group lookup", &err))?;
        let response = self
            .http
            .put(&format!("{}/groups/{}", self.user_url(user_id), group.id))
            .bearer_auth(&token)
            .send()
            .await
            .map_err(|err| unavailable("group membership", &err))?;
        accepted("group membership", response).await.map(drop)
    }

    async fn leave_organization(
        &self,
        user_id: Uuid,
        tenant_id: Uuid,
    ) -> Result<(), CanonicalError> {
        self.update_user(user_id, |user| {
            let Some(attributes) = user.get_mut("attributes").and_then(Value::as_object_mut) else {
                return false;
            };
            if attributes.get("tenant_id") != Some(&json!([tenant_id])) {
                return false;
            }
            attributes.remove("tenant_id");
            true
        })
        .await
    }

    async fn mark_verified(&self, user_id: Uuid) -> Result<(), CanonicalError> {
        self.update_user(user_id, |user| {
            user.insert("emailVerified".to_owned(), json!(true));
            user.insert("requiredActions".to_owned(), json!([]));
            true
        })
        .await
    }
}

/// No Keycloak in this deployment (`make run`, tests): users exist only in the static
/// identity provider, so there is nobody to mail and no social sign-in.
pub struct NoIdentityProvider;

#[async_trait]
impl SelfSignupIdpV1 for NoIdentityProvider {
    async fn identify(&self, _access_token: &str) -> Result<SignedInIdentity, CanonicalError> {
        Err(SignupResourceError::failed_precondition()
            .with_precondition_violation(
                "keycloak",
                "social sign-up needs Keycloak, which this deployment does not run",
                "NO_IDENTITY_PROVIDER",
            )
            .create())
    }

    async fn send_verification_email(&self, user_id: Uuid) -> Result<(), CanonicalError> {
        tracing::warn!(%user_id, "no identity provider: verification email not sent");
        Ok(())
    }

    async fn send_password_setup_email(&self, user_id: Uuid) -> Result<(), CanonicalError> {
        tracing::warn!(%user_id, "no identity provider: set-password email not sent");
        Ok(())
    }

    async fn join_organization(&self, _: Uuid, _: Uuid) -> Result<(), CanonicalError> {
        Ok(())
    }

    async fn leave_organization(&self, _: Uuid, _: Uuid) -> Result<(), CanonicalError> {
        Ok(())
    }

    async fn mark_verified(&self, _user_id: Uuid) -> Result<(), CanonicalError> {
        Ok(())
    }
}

async fn accepted(operation: &str, response: HttpResponse) -> Result<HttpResponse, CanonicalError> {
    let status = response.status();
    if status.is_success() {
        return Ok(response);
    }
    // Keycloak's fixed error text ("User is disabled"), never the rest of the body.
    let body = response.bytes().await.unwrap_or_default();
    let refusal: Refusal = serde_json::from_slice(&body).unwrap_or_default();
    Err(unavailable(
        operation,
        &format!("HTTP {status} {}", refusal.error_message),
    ))
}

/// The log names the operation; neither it nor the answer carries tokens or bodies.
fn unavailable(operation: &str, err: &dyn std::fmt::Display) -> CanonicalError {
    tracing::warn!(operation, error = %err, "keycloak call failed");
    CanonicalError::service_unavailable().create()
}

/// Percent-encodes a query value.
fn encode(value: &str) -> String {
    let mut encoded = String::with_capacity(value.len());
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) {
            encoded.push(char::from(byte));
        } else {
            encoded.push('%');
            for digit in [byte >> 4, byte & 0xF] {
                encoded.extend(char::from_digit(digit.into(), 16).map(|c| c.to_ascii_uppercase()));
            }
        }
    }
    encoded
}

#[cfg(test)]
#[path = "keycloak_tests.rs"]
mod keycloak_tests;
