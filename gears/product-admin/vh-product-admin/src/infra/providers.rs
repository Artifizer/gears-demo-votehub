//! The admin providers of the gears, listed in Types Registry
//! (docs/arch/product-administration.md §3.1): a new gear needs no change here.

use std::sync::Arc;

use async_trait::async_trait;
use toolkit::client_hub::{ClientHub, ClientScope};
use toolkit_canonical_errors::CanonicalError;
use toolkit_security::PlatformSecurityContext;
use types_registry_sdk::{
    GtsIdPattern, ListEntitiesRequest, PlatformTypesRegistryApi, PlatformTypesRegistryApiExt,
};
use vh_product_admin_sdk::AdminResourcesV1;
use vh_product_admin_sdk::gts::PROVIDER_TYPE;

use crate::domain::ports::Providers;

/// The providers registered in the hub.
pub struct HubProviders(pub Arc<ClientHub>);

#[async_trait]
impl Providers for HubProviders {
    async fn all(&self) -> Result<Vec<Arc<dyn AdminResourcesV1>>, CanonicalError> {
        let registry = self
            .0
            .get::<dyn PlatformTypesRegistryApi>()
            .map_err(|err| {
                tracing::warn!(error = %err, "Types Registry is not available");
                CanonicalError::service_unavailable().create()
            })?;
        let pattern = GtsIdPattern::try_new(PROVIDER_TYPE)
            .map_err(|err| CanonicalError::internal(err.to_string()).create())?;
        let query = ListEntitiesRequest::matching(pattern);
        let caller = PlatformSecurityContext::outbound_marker();
        let mut providers = Vec::new();
        for instance in registry.list_instances(&caller, query).await? {
            let scope = ClientScope::gts_id(instance.id.as_ref());
            match self.0.get_scoped::<dyn AdminResourcesV1>(&scope) {
                Ok(provider) => providers.push(provider),
                // Published by a gear that does not run in this server.
                Err(err) => tracing::warn!(error = %err, "an admin provider is not running"),
            }
        }
        Ok(providers)
    }
}
