//! The in-process implementation of [`LicensingApi`].

use std::sync::Arc;

use async_trait::async_trait;
use toolkit_canonical_errors::CanonicalError;
use toolkit_security::SecurityContext;
use uuid::Uuid;
use vh_licensing_sdk::LicensingApi;
use vh_licensing_sdk::models::{ActiveElection, Catalog, License, NewAccount, PlanChange};

use crate::domain::LicensingService;

/// [`LicensingApi`] over the domain service, with no serialization.
pub struct LicensingLocalClient {
    service: Arc<LicensingService>,
}

impl LicensingLocalClient {
    /// A client of `service`.
    #[must_use]
    pub fn new(service: Arc<LicensingService>) -> Self {
        Self { service }
    }
}

#[async_trait]
impl LicensingApi for LicensingLocalClient {
    async fn get_catalog(&self, ctx: SecurityContext) -> Result<Catalog, CanonicalError> {
        self.service.catalog(&ctx).await
    }

    async fn get_license(&self, ctx: SecurityContext) -> Result<License, CanonicalError> {
        self.service.license(&ctx).await
    }

    async fn change_plan(
        &self,
        ctx: SecurityContext,
        change: PlanChange,
    ) -> Result<License, CanonicalError> {
        self.service.change_plan(&ctx, change).await
    }

    async fn provision_account(
        &self,
        ctx: SecurityContext,
        account: NewAccount,
    ) -> Result<License, CanonicalError> {
        self.service.provision(&ctx, account).await
    }

    async fn get_tenant_license(
        &self,
        ctx: SecurityContext,
        tenant_id: Uuid,
    ) -> Result<License, CanonicalError> {
        self.service.tenant_license(&ctx, tenant_id).await
    }

    async fn allocate_active_election(
        &self,
        ctx: SecurityContext,
        election: ActiveElection,
    ) -> Result<License, CanonicalError> {
        self.service.allocate(&ctx, election).await
    }

    async fn return_active_election(
        &self,
        ctx: SecurityContext,
        election_id: Uuid,
    ) -> Result<(), CanonicalError> {
        self.service.give_back(&ctx, election_id).await
    }
}
