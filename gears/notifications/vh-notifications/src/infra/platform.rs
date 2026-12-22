//! [`Platform`] on Tenant Resolver, Account Management, Election Manager and Results
//! Engine, called with the gear's own identity.

use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;

use account_management_sdk::AccountManagementClient;
use account_management_sdk::idp_user::{IdpUser, IdpUserPagination, ListUsersQuery};
use async_trait::async_trait;
use tenant_resolver_sdk::{
    BarrierMode, GetAncestorsOptions, GetDescendantsOptions, TenantId, TenantResolverClient,
    TenantResolverError,
};
use toolkit::client_hub::ClientHub;
use toolkit_canonical_errors::CanonicalError;
use toolkit_security::SecurityContext;
use uuid::Uuid;
use vh_elections_sdk::ElectionsApi;
use vh_elections_sdk::models::Election;
use vh_results_sdk::ResultsApi;
use vh_results_sdk::models::ElectionResults;

use crate::domain::ports::{Contact, Platform};

/// The other gears, looked up at each call: some of them start after this one.
pub struct HubPlatform {
    hub: Arc<ClientHub>,
    identity: SecurityContext,
}

fn resolver_failed(err: &TenantResolverError) -> CanonicalError {
    CanonicalError::internal(format!("tenant resolver: {err}")).create()
}

impl HubPlatform {
    /// The gears registered in `hub`, called as `identity`.
    #[must_use]
    pub fn new(hub: Arc<ClientHub>, identity: SecurityContext) -> Self {
        Self { hub, identity }
    }

    fn client<T: ?Sized + Send + Sync + 'static>(&self) -> Result<Arc<T>, CanonicalError> {
        self.hub.get::<T>().map_err(|err| {
            tracing::warn!(error = %err, "a gear Notification Manager needs is not available");
            CanonicalError::service_unavailable().create()
        })
    }

    /// The organization of the tenant, then the tenants below it.
    async fn organization(&self, tenant_id: Uuid) -> Result<Vec<Uuid>, CanonicalError> {
        let top = self.lineage(tenant_id).await?;
        let top = top.last().copied().unwrap_or(tenant_id);
        let options = GetDescendantsOptions {
            status: Vec::new(),
            barrier_mode: BarrierMode::Respect,
            max_depth: None,
        };
        let below = self
            .client::<dyn TenantResolverClient>()?
            .get_descendants(&self.identity, TenantId(top), &options)
            .await
            .map_err(|err| resolver_failed(&err))?;
        let below = below.descendants.iter().map(|tenant| tenant.id.0);
        Ok(std::iter::once(top).chain(below).collect())
    }

    /// The users among `ids` whose home is the tenant.
    async fn users(&self, tenant_id: Uuid, ids: &[Uuid]) -> Result<Vec<IdpUser>, CanonicalError> {
        let accounts = self.client::<dyn AccountManagementClient>()?;
        let query = ListUsersQuery::with_ids(ids.iter().copied())
            .map_err(|err| CanonicalError::internal(err.to_string()).create())?;
        let mut found = Vec::new();
        let mut next = query.clone();
        loop {
            let page = accounts.list_users(&self.identity, tenant_id, next).await?;
            found.extend(page.items);
            let Some(cursor) = page.page_info.next_cursor else {
                return Ok(found);
            };
            next = query.clone();
            next.pagination = IdpUserPagination::new(query.pagination.top(), Some(cursor))
                .map_err(|err| CanonicalError::internal(err.to_string()).create())?;
        }
    }
}

/// How to write to a user; none without a mail address.
fn contact(user: IdpUser) -> Option<(Uuid, Contact)> {
    let full = [user.first_name.as_deref(), user.last_name.as_deref()];
    let full = full.into_iter().flatten().collect::<Vec<_>>().join(" ");
    let name = user
        .display_name
        .filter(|name| !name.trim().is_empty())
        .or(Some(full).filter(|name| !name.trim().is_empty()))
        .unwrap_or(user.username);
    let email = user.email?;
    Some((user.id, Contact { email, name }))
}

#[async_trait]
impl Platform for HubPlatform {
    async fn lineage(&self, tenant_id: Uuid) -> Result<Vec<Uuid>, CanonicalError> {
        let options = GetAncestorsOptions {
            barrier_mode: BarrierMode::Respect,
        };
        let above = self
            .client::<dyn TenantResolverClient>()?
            .get_ancestors(&self.identity, TenantId(tenant_id), &options)
            .await;
        match above {
            Ok(above) => {
                let above = above.ancestors.iter().map(|tenant| tenant.id.0);
                Ok(std::iter::once(tenant_id).chain(above).collect())
            }
            // Deleted meanwhile, and its webhooks with it.
            Err(TenantResolverError::TenantNotFound { .. }) => Ok(Vec::new()),
            Err(err) => Err(resolver_failed(&err)),
        }
    }

    async fn contacts(
        &self,
        tenant_id: Uuid,
        ids: &[Uuid],
    ) -> Result<HashMap<Uuid, Contact>, CanonicalError> {
        let mut missing: BTreeSet<Uuid> = ids.iter().copied().collect();
        let mut found = HashMap::new();
        for home in self.organization(tenant_id).await? {
            if missing.is_empty() {
                break;
            }
            let wanted: Vec<Uuid> = missing.iter().copied().collect();
            let top = usize::try_from(IdpUserPagination::MAX_TOP).unwrap_or(1);
            for some in wanted.chunks(top) {
                for user in self.users(home, some).await? {
                    missing.remove(&user.id);
                    found.extend(contact(user));
                }
            }
        }
        Ok(found)
    }

    async fn election(&self, id: Uuid) -> Result<Option<Election>, CanonicalError> {
        let elections = self.client::<dyn ElectionsApi>()?;
        match elections.get_election(self.identity.clone(), id).await {
            Ok(election) => Ok(Some(election)),
            Err(CanonicalError::NotFound { .. }) => Ok(None),
            Err(err) => Err(err),
        }
    }

    async fn results(&self, id: Uuid) -> Result<ElectionResults, CanonicalError> {
        let results = self.client::<dyn ResultsApi>()?;
        results.get_results(self.identity.clone(), id).await
    }
}
