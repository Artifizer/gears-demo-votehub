//! [`Secrets`] in the platform's credential store (ADR-0014). A secret belongs to the
//! tenant of its webhook: the gear acts there with its own identity.

use std::sync::Arc;

use async_trait::async_trait;
use credstore_sdk::{
    CredStoreClientV1, CredStoreError, SecretRef, SecretValue, SharingMode, WritePrecondition,
};
use toolkit::client_hub::ClientHub;
use toolkit_canonical_errors::CanonicalError;
use toolkit_security::SecurityContext;
use uuid::Uuid;
use vh_notifications_sdk::models::Webhook;

use crate::domain::ports::Secrets;

/// `CredStore`, looked up at each call.
pub struct HubSecrets {
    /// Where it is registered.
    pub hub: Arc<ClientHub>,
    /// The gear's own subject.
    pub subject_id: Uuid,
}

fn failed(err: &CredStoreError) -> CanonicalError {
    match err {
        CredStoreError::ServiceUnavailable { .. } | CredStoreError::NoPluginAvailable => {
            CanonicalError::service_unavailable().create()
        }
        err => CanonicalError::internal(format!("credential store: {err}")).create(),
    }
}

/// Where a secret is.
struct Place {
    store: Arc<dyn CredStoreClientV1>,
    /// The gear's identity in the tenant of the webhook.
    ctx: SecurityContext,
    key: SecretRef,
}

impl HubSecrets {
    fn place(&self, webhook: &Webhook) -> Result<Place, CanonicalError> {
        let store = self
            .hub
            .get::<dyn CredStoreClientV1>()
            .map_err(|_| CanonicalError::service_unavailable().create())?;
        let ctx = SecurityContext::builder()
            .subject_id(self.subject_id)
            .subject_tenant_id(webhook.owner_tenant_id)
            .build()
            .map_err(|err| CanonicalError::internal(err.to_string()).create())?;
        let name = webhook.credential_ref.clone().unwrap_or_default();
        let key = SecretRef::new(name).map_err(|err| failed(&err))?;
        Ok(Place { store, ctx, key })
    }
}

#[async_trait]
impl Secrets for HubSecrets {
    async fn put(&self, webhook: &Webhook, secret: String) -> Result<(), CanonicalError> {
        let Place { store, ctx, key } = self.place(webhook)?;
        let sharing = SharingMode::Tenant;
        let replaced = store
            .put(
                &ctx,
                &key,
                SecretValue::from(secret.clone()),
                sharing,
                WritePrecondition::Exists,
            )
            .await;
        match replaced {
            // How the store says that there is nothing to replace.
            Err(CredStoreError::Conflict | CredStoreError::NotFound) => store
                .create(&ctx, &key, SecretValue::from(secret), sharing)
                .await
                .map_err(|err| failed(&err)),
            other => other.map_err(|err| failed(&err)),
        }
    }

    async fn get(&self, webhook: &Webhook) -> Result<Option<Vec<u8>>, CanonicalError> {
        let Place { store, ctx, key } = self.place(webhook)?;
        match store.get(&ctx, &key).await {
            Ok(found) => Ok(found.map(|secret| secret.value.as_bytes().to_vec())),
            Err(CredStoreError::NotFound) => Ok(None),
            Err(err) => Err(failed(&err)),
        }
    }

    async fn delete(&self, webhook: &Webhook) -> Result<(), CanonicalError> {
        let Place { store, ctx, key } = self.place(webhook)?;
        let deleted = store.delete(&ctx, &key, WritePrecondition::Exists).await;
        match deleted {
            Err(CredStoreError::NotFound) => Ok(()),
            other => other.map_err(|err| failed(&err)),
        }
    }
}
