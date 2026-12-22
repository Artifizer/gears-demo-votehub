//! [`Directory`] on Tenant Resolver and Resource Group.
//!
//! Resource Group asks the `AuthZ` Resolver, and so this gear, for its own decisions:
//! it initializes after this gear and is looked up when a decision needs it, through
//! its unscoped read interface for decision points.

use std::sync::Arc;

use account_management_sdk::gts::{USER_GROUP_RG_TYPE_CODE, USER_RESOURCE_TYPE};
use async_trait::async_trait;
use resource_group_sdk::ResourceGroupReadHierarchy;
use tenant_resolver_sdk::{
    BarrierMode, GetAncestorsOptions, GetDescendantsOptions, GetTenantsOptions, TenantId,
    TenantResolverClient, TenantResolverError,
};
use toolkit::client_hub::ClientHub;
use toolkit_canonical_errors::CanonicalError;
use toolkit_gts::gts_id;
use toolkit_odata::{CursorV1, ODataOrderBy, ODataQuery, OrderKey, SortDir, parse_filter_string};
use toolkit_security::SecurityContext;
use uuid::Uuid;

use vh_access_sdk::models::MyGroup;

use crate::domain::ports::{Directory, PortError, TenantNode};

/// The group type of an election collection. Election Manager registers it, and depends
/// on this gear, so its SDK cannot be used here.
const COLLECTION: &str = gts_id!("cf.core.rg.group.v1~vh.votehub.elections.collection.v1~");

/// The platform's tenant tree and user groups.
pub struct PlatformDirectory {
    tenants: Arc<dyn TenantResolverClient>,
    hub: Arc<ClientHub>,
}

impl PlatformDirectory {
    /// A directory resolving Resource Group from `hub` at each use.
    #[must_use]
    pub fn new(tenants: Arc<dyn TenantResolverClient>, hub: Arc<ClientHub>) -> Self {
        Self { tenants, hub }
    }

    fn groups(&self) -> Result<Arc<dyn ResourceGroupReadHierarchy>, PortError> {
        self.hub
            .get::<dyn ResourceGroupReadHierarchy>()
            .map_err(|err| PortError(format!("resource group is not available: {err}")))
    }

    /// The tenant of the group, when it is of the type.
    async fn tenant_of(&self, group_id: Uuid, code: &str) -> Result<Option<Uuid>, PortError> {
        match self
            .groups()?
            .get_group(&SecurityContext::anonymous(), group_id)
            .await
        {
            Ok(group) => Ok((group.code == code).then_some(group.hierarchy.tenant_id)),
            Err(CanonicalError::NotFound { .. }) => Ok(None),
            Err(err) => Err(groups_failed(&err)),
        }
    }
}

#[async_trait]
impl Directory for PlatformDirectory {
    async fn subtree(
        &self,
        tenant_id: Uuid,
        across_barriers: bool,
    ) -> Result<Vec<Uuid>, PortError> {
        let options = GetDescendantsOptions {
            status: Vec::new(),
            barrier_mode: if across_barriers {
                BarrierMode::Ignore
            } else {
                BarrierMode::Respect
            },
            max_depth: None,
        };
        let found = self
            .tenants
            .get_descendants(&SecurityContext::anonymous(), TenantId(tenant_id), &options)
            .await;
        match found {
            Ok(found) => Ok(std::iter::once(found.tenant.id.0)
                .chain(found.descendants.iter().map(|tenant| tenant.id.0))
                .collect()),
            Err(TenantResolverError::TenantNotFound { .. }) => Ok(Vec::new()),
            Err(err) => Err(tenants_failed(&err)),
        }
    }

    async fn lineage(&self, tenant_id: Uuid) -> Result<Vec<Uuid>, PortError> {
        let options = GetAncestorsOptions {
            barrier_mode: BarrierMode::Respect,
        };
        let found = self
            .tenants
            .get_ancestors(&SecurityContext::anonymous(), TenantId(tenant_id), &options)
            .await;
        match found {
            Ok(found) => Ok(std::iter::once(tenant_id)
                .chain(found.ancestors.iter().map(|tenant| tenant.id.0))
                .collect()),
            Err(TenantResolverError::TenantNotFound { .. }) => Ok(Vec::new()),
            Err(err) => Err(tenants_failed(&err)),
        }
    }

    async fn members_of(&self, group_id: Uuid) -> Result<Vec<Uuid>, PortError> {
        let groups = self.groups()?;
        let ctx = SecurityContext::anonymous();
        let mut members = Vec::new();
        let mut below = ODataQuery::new();
        loop {
            let page = groups
                .get_group_descendants(&ctx, group_id, &below)
                .await
                .map_err(|err| groups_failed(&err))?;
            for group in page.items {
                let filter = parse_filter_string(&format!(
                    "resource_type eq '{USER_RESOURCE_TYPE}' and group_id eq {}",
                    group.id
                ))
                .map_err(|err| PortError(format!("membership filter: {err}")))?
                .into_expr();
                // By member: Resource Group's own order, the group, loses all but the
                // first page of one group's members.
                let mut query =
                    ODataQuery::new()
                        .with_filter(filter.clone())
                        .with_order(ODataOrderBy(vec![OrderKey {
                            field: "resource_id".to_owned(),
                            dir: SortDir::Asc,
                        }]));
                loop {
                    let links = groups
                        .list_memberships(&ctx, &query)
                        .await
                        .map_err(|err| groups_failed(&err))?;
                    members.extend(
                        links
                            .items
                            .iter()
                            .filter_map(|link| Uuid::parse_str(&link.resource_id).ok()),
                    );
                    let Some(next) = links.page_info.next_cursor else {
                        break;
                    };
                    query = ODataQuery::new()
                        .with_filter(filter.clone())
                        .with_cursor(cursor(&next)?);
                }
            }
            let Some(next) = page.page_info.next_cursor else {
                return Ok(members);
            };
            below = ODataQuery::new().with_cursor(cursor(&next)?);
        }
    }

    async fn account_of(&self, tenant_id: Uuid) -> Result<Uuid, PortError> {
        vh_gear_support::tenancy::account_of(self.tenants.as_ref(), tenant_id)
            .await
            .map_err(|err| tenants_failed(&err))
    }

    async fn root(&self) -> Result<Uuid, PortError> {
        self.tenants
            .get_root_tenant(&SecurityContext::anonymous())
            .await
            .map(|tenant| tenant.id.0)
            .map_err(|err| tenants_failed(&err))
    }

    async fn describe(&self, tenant_ids: &[Uuid]) -> Result<Vec<TenantNode>, PortError> {
        let ids: Vec<TenantId> = tenant_ids.iter().copied().map(TenantId).collect();
        let found = self
            .tenants
            .get_tenants(
                &SecurityContext::anonymous(),
                &ids,
                &GetTenantsOptions::default(),
            )
            .await
            .map_err(|err| tenants_failed(&err))?;
        Ok(found
            .into_iter()
            .map(|tenant| TenantNode {
                id: tenant.id.0,
                name: tenant.name,
                parent_id: tenant.parent_id.map(|parent| parent.0),
                tenant_type: tenant.tenant_type,
            })
            .collect())
    }

    async fn groups_of(&self, user_id: Uuid) -> Result<Vec<MyGroup>, PortError> {
        let groups = self.groups()?;
        let ctx = SecurityContext::anonymous();
        let filter = parse_filter_string(&format!(
            "resource_type eq '{USER_RESOURCE_TYPE}' and resource_id eq '{user_id}'"
        ))
        .map_err(|err| PortError(format!("membership filter: {err}")))?
        .into_expr();
        let mut found = Vec::new();
        let mut query = ODataQuery::new().with_filter(filter.clone());
        loop {
            let page = groups
                .list_memberships(&ctx, &query)
                .await
                .map_err(|err| groups_failed(&err))?;
            for membership in page.items {
                let ancestors = groups
                    .get_group_ancestors(&ctx, membership.group_id, &ODataQuery::new())
                    .await
                    .map_err(|err| groups_failed(&err))?;
                found.extend(ancestors.items.into_iter().map(|group| MyGroup {
                    id: group.id,
                    name: group.name,
                    parent_id: group.hierarchy.parent_id,
                    tenant_id: group.hierarchy.tenant_id,
                }));
            }
            let Some(next) = page.page_info.next_cursor else {
                break;
            };
            query = ODataQuery::new()
                .with_filter(filter.clone())
                .with_cursor(cursor(&next)?);
        }
        found.sort_unstable_by_key(|group| group.id);
        found.dedup_by_key(|group| group.id);
        Ok(found)
    }

    async fn group_tenant(&self, group_id: Uuid) -> Result<Option<Uuid>, PortError> {
        self.tenant_of(group_id, USER_GROUP_RG_TYPE_CODE).await
    }

    async fn collection_tenant(&self, group_id: Uuid) -> Result<Option<Uuid>, PortError> {
        self.tenant_of(group_id, COLLECTION).await
    }
}

fn cursor(token: &str) -> Result<CursorV1, PortError> {
    CursorV1::decode(token).map_err(|err| PortError(format!("resource group cursor: {err}")))
}

fn tenants_failed(err: &TenantResolverError) -> PortError {
    PortError(format!("tenant resolver: {err}"))
}

fn groups_failed(err: &CanonicalError) -> PortError {
    PortError(format!("resource group: {err}"))
}
