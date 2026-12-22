//! Tenants and users, from Account Management as the caller sees them.

use std::sync::Arc;

use account_management_sdk::AccountManagementClient;
use account_management_sdk::idp_user::{IdpUserPagination, ListUsersQuery};
use account_management_sdk::tenant::{Tenant as AccountTenant, TenantStatus};
use async_trait::async_trait;
use chrono::DateTime;
use futures_util::{StreamExt, TryStreamExt, stream};
use toolkit::client_hub::ClientHub;
use toolkit_canonical_errors::CanonicalError;
use toolkit_odata::{CursorV1, ODataQuery};
use toolkit_security::SecurityContext;
use uuid::Uuid;

use crate::domain::ports::{Directory, Tenant};

/// Requests to Account Management at the same time: each is one to the identity provider.
const AT_ONCE: usize = 8;
/// Tenants per request.
const PAGE: u64 = 100;

/// Account Management, looked up at each call: it may start after this gear.
pub struct HubDirectory(pub Arc<ClientHub>);

fn failed(err: &dyn std::fmt::Display) -> CanonicalError {
    CanonicalError::internal(format!("account management: {err}")).create()
}

impl HubDirectory {
    fn accounts(&self) -> Result<Arc<dyn AccountManagementClient>, CanonicalError> {
        self.0.get::<dyn AccountManagementClient>().map_err(|err| {
            tracing::warn!(error = %err, "Account Management is not available");
            CanonicalError::service_unavailable().create()
        })
    }
}

async fn children(
    accounts: &dyn AccountManagementClient,
    ctx: &SecurityContext,
    parent: Uuid,
) -> Result<Vec<AccountTenant>, CanonicalError> {
    let mut children = Vec::new();
    let mut query = ODataQuery::new().with_limit(PAGE);
    loop {
        let page = accounts.list_children(ctx, parent, &query).await?;
        children.extend(page.items);
        let Some(cursor) = page.page_info.next_cursor else {
            return Ok(children);
        };
        let cursor = CursorV1::decode(&cursor).map_err(|e| failed(&e))?;
        query = ODataQuery::new().with_limit(PAGE).with_cursor(cursor);
    }
}

async fn users(
    accounts: &dyn AccountManagementClient,
    ctx: &SecurityContext,
    tenant: Uuid,
) -> Result<u64, CanonicalError> {
    let top = IdpUserPagination::MAX_TOP;
    let mut total = 0;
    let mut cursor = None;
    loop {
        let pagination = IdpUserPagination::new(top, cursor).map_err(|e| failed(&e))?;
        let page = accounts
            .list_users(ctx, tenant, ListUsersQuery::new(pagination))
            .await?;
        total += page.items.len() as u64;
        cursor = page.page_info.next_cursor;
        if cursor.is_none() {
            return Ok(total);
        }
    }
}

#[async_trait]
impl Directory for HubDirectory {
    async fn tenants(
        &self,
        ctx: &SecurityContext,
        root: Uuid,
    ) -> Result<Vec<Tenant>, CanonicalError> {
        let accounts = self.accounts()?;
        let mut all = Vec::new();
        let mut parents = vec![root];
        // One level of the tree after the other.
        while !parents.is_empty() {
            let level: Vec<Vec<AccountTenant>> = stream::iter(parents)
                .map(|parent| children(accounts.as_ref(), ctx, parent))
                .buffer_unordered(AT_ONCE)
                .try_collect()
                .await?;
            parents = Vec::new();
            for tenant in level.into_iter().flatten() {
                if tenant.status == TenantStatus::Deleted {
                    continue;
                }
                if tenant.child_count > 0 {
                    parents.push(tenant.id.0);
                }
                all.push(Tenant {
                    id: tenant.id.0,
                    is_organization: tenant.parent_id.is_some_and(|parent| parent.0 == root),
                    created_at: DateTime::from_timestamp(tenant.created_at.unix_timestamp(), 0)
                        .unwrap_or_default(),
                });
            }
        }
        Ok(all)
    }

    async fn users(&self, ctx: &SecurityContext, tenants: &[Uuid]) -> Result<u64, CanonicalError> {
        let accounts = self.accounts()?;
        stream::iter(tenants.to_vec())
            .map(|tenant| users(accounts.as_ref(), ctx, tenant))
            .buffer_unordered(AT_ONCE)
            .try_fold(0, |total, users| async move { Ok(total + users) })
            .await
    }
}
