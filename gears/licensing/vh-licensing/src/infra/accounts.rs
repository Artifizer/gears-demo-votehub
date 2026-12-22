//! [`Accounts`] on Tenant Resolver.

use std::sync::Arc;

use async_trait::async_trait;
use tenant_resolver_sdk::TenantResolverClient;
use uuid::Uuid;

use crate::domain::ports::{Accounts, PortError};

/// Accounts of the platform's tenant tree.
pub struct TenantAccounts(pub Arc<dyn TenantResolverClient>);

#[async_trait]
impl Accounts for TenantAccounts {
    async fn account_of(&self, tenant_id: Uuid) -> Result<Uuid, PortError> {
        vh_gear_support::tenancy::account_of(self.0.as_ref(), tenant_id)
            .await
            .map_err(|err| PortError(format!("tenant resolver: {err}")))
    }
}
