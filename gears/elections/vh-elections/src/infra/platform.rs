//! [`Platform`] on Tenant Resolver, Resource Group, Access and Licensing, called with the
//! gear's own identity: which groups and roles exist is not something the manager who
//! opens an election, or the clock, has to be allowed to read.

use std::collections::BTreeSet;
use std::sync::Arc;

use account_management_sdk::gts::{USER_GROUP_RG_TYPE_CODE, USER_RESOURCE_TYPE};
use async_trait::async_trait;
use resource_group_sdk::{CreateGroupRequest, ResourceGroupClient};
use tenant_resolver_sdk::{
    BarrierMode, GetDescendantsOptions, TenantId, TenantResolverClient, TenantResolverError,
};
use toolkit::client_hub::ClientHub;
use toolkit_canonical_errors::CanonicalError;
use toolkit_odata::{CursorV1, ODataOrderBy, ODataQuery, OrderKey, SortDir, parse_filter_string};
use toolkit_security::SecurityContext;
use uuid::Uuid;
use vh_access_sdk::AccessApi;
use vh_access_sdk::models::{Role, RoleHolderQuery};
use vh_elections_sdk::gts::{COLLECTION_GROUP_TYPE, ELECTION_TYPE};
use vh_elections_sdk::models::EligibleGroup;
use vh_gear_support::tenancy::account_of;
use vh_licensing_sdk::LicensingApi;
use vh_licensing_sdk::models::{ActiveElection, License};

use crate::domain::ports::Platform;

/// Name of the collection of elections that name none.
const DEFAULT_COLLECTION: &str = "General";

/// The other gears, looked up at each call: some of them start after this one.
pub struct HubPlatform {
    hub: Arc<ClientHub>,
    identity: SecurityContext,
}

impl HubPlatform {
    /// The gears registered in `hub`, called as `identity`.
    #[must_use]
    pub fn new(hub: Arc<ClientHub>, identity: SecurityContext) -> Self {
        Self { hub, identity }
    }

    fn client<T: ?Sized + Send + Sync + 'static>(&self) -> Result<Arc<T>, CanonicalError> {
        self.hub.get::<T>().map_err(|err| {
            tracing::warn!(error = %err, "a gear Election Manager needs is not available");
            CanonicalError::service_unavailable().create()
        })
    }

    fn groups(&self) -> Result<Arc<dyn ResourceGroupClient>, CanonicalError> {
        self.client()
    }

    fn licensing(&self) -> Result<Arc<dyn LicensingApi>, CanonicalError> {
        self.client()
    }

    /// The tenant and type of a group; `None` when it does not exist.
    async fn group(&self, id: Uuid) -> Result<Option<(Uuid, String)>, CanonicalError> {
        match self.groups()?.get_group(&self.identity, id).await {
            Ok(group) => Ok(Some((group.hierarchy.tenant_id, group.code))),
            Err(CanonicalError::NotFound { .. }) => Ok(None),
            Err(err) => Err(err),
        }
    }

    /// Whether `tenant_id` is `ancestor` or below it, within the organization.
    async fn is_within(&self, tenant_id: Uuid, ancestor: Uuid) -> Result<bool, CanonicalError> {
        if tenant_id == ancestor {
            return Ok(true);
        }
        let options = GetDescendantsOptions {
            status: Vec::new(),
            barrier_mode: BarrierMode::Respect,
            max_depth: None,
        };
        let below = self
            .client::<dyn TenantResolverClient>()?
            .get_descendants(&self.identity, TenantId(ancestor), &options)
            .await;
        match below {
            Ok(below) => Ok(below.descendants.iter().any(|t| t.id.0 == tenant_id)),
            Err(TenantResolverError::TenantNotFound { .. }) => Ok(false),
            Err(err) => Err(CanonicalError::internal(format!("tenant resolver: {err}")).create()),
        }
    }

    /// The group, and the groups nested in it when they are asked for.
    async fn with_nested(&self, group: EligibleGroup) -> Result<BTreeSet<Uuid>, CanonicalError> {
        let mut found = BTreeSet::from([group.group_id]);
        if !group.include_subgroups {
            return Ok(found);
        }
        let groups = self.groups()?;
        let mut query = ODataQuery::new();
        loop {
            let page = match groups
                .get_group_descendants(&self.identity, group.group_id, &query)
                .await
            {
                Ok(page) => page,
                Err(CanonicalError::NotFound { .. }) => return Ok(found),
                Err(err) => return Err(err),
            };
            found.extend(page.items.iter().map(|group| group.id));
            let Some(next) = page.page_info.next_cursor else {
                return Ok(found);
            };
            query = ODataQuery::new().with_cursor(cursor(&next)?);
        }
    }

    async fn members(&self, group_id: Uuid) -> Result<BTreeSet<Uuid>, CanonicalError> {
        let filter = parse_filter_string(&format!(
            "resource_type eq '{USER_RESOURCE_TYPE}' and group_id eq {group_id}"
        ))
        .map_err(|err| internal("membership filter", &err))?
        .into_expr();
        let groups = self.groups()?;
        let mut found = BTreeSet::new();
        let mut query = by_member(ODataQuery::new().with_filter(filter.clone()));
        loop {
            let page = groups.list_memberships(&self.identity, &query).await?;
            found.extend(
                page.items
                    .iter()
                    .filter_map(|link| Uuid::parse_str(&link.resource_id).ok()),
            );
            let Some(next) = page.page_info.next_cursor else {
                return Ok(found);
            };
            query = ODataQuery::new()
                .with_filter(filter.clone())
                .with_cursor(cursor(&next)?);
        }
    }
}

/// Orders memberships by member. By default Resource Group pages by the group alone, so
/// within one group everything after the first page is lost. Later pages take the
/// order from their cursor.
fn by_member(query: ODataQuery) -> ODataQuery {
    query.with_order(ODataOrderBy(vec![OrderKey {
        field: "resource_id".to_owned(),
        dir: SortDir::Asc,
    }]))
}

fn internal(what: &str, err: &dyn std::fmt::Display) -> CanonicalError {
    CanonicalError::internal(format!("{what}: {err}")).create()
}

fn cursor(token: &str) -> Result<CursorV1, CanonicalError> {
    CursorV1::decode(token).map_err(|err| internal("resource group cursor", &err))
}

#[async_trait]
impl Platform for HubPlatform {
    async fn has_user_group(
        &self,
        tenant_id: Uuid,
        group_id: Uuid,
    ) -> Result<bool, CanonicalError> {
        match self.group(group_id).await? {
            Some((owner, code)) if code == USER_GROUP_RG_TYPE_CODE => {
                self.is_within(owner, tenant_id).await
            }
            _ => Ok(false),
        }
    }

    async fn has_collection(
        &self,
        tenant_id: Uuid,
        group_id: Uuid,
    ) -> Result<bool, CanonicalError> {
        match self.group(group_id).await? {
            Some((owner, code)) if code == COLLECTION_GROUP_TYPE => {
                self.is_within(tenant_id, owner).await
            }
            _ => Ok(false),
        }
    }

    async fn default_collection(&self, tenant_id: Uuid) -> Result<Uuid, CanonicalError> {
        let tenants = self.client::<dyn TenantResolverClient>()?;
        let account = account_of(tenants.as_ref(), tenant_id)
            .await
            .map_err(|err| internal("tenant resolver", &err))?;
        // One per organization, whoever asks first.
        let id = Uuid::new_v5(&account, DEFAULT_COLLECTION.as_bytes());
        if self.group(id).await?.is_some() {
            return Ok(id);
        }
        // A group with a chosen id is made in the tenant of the caller only.
        let inside = SecurityContext::builder()
            .subject_id(self.identity.subject_id())
            .subject_tenant_id(account)
            .build()
            .map_err(|err| internal("service identity", &err))?;
        let collection =
            CreateGroupRequest::new(COLLECTION_GROUP_TYPE, DEFAULT_COLLECTION).with_id(Some(id));
        let made = self.groups()?.create_group(&inside, collection).await;
        match made {
            Ok(_) => Ok(id),
            // Someone else was first.
            Err(err) => match self.group(id).await? {
                Some(_) => Ok(id),
                None => Err(err),
            },
        }
    }

    async fn join_collection(
        &self,
        collection: Uuid,
        election_id: Uuid,
    ) -> Result<(), CanonicalError> {
        let joined = self
            .groups()?
            .add_membership(
                &self.identity,
                collection,
                ELECTION_TYPE,
                &election_id.to_string(),
            )
            .await;
        match joined {
            Ok(_) | Err(CanonicalError::AlreadyExists { .. }) => Ok(()),
            Err(err) => Err(err),
        }
    }

    async fn leave_collection(
        &self,
        collection: Uuid,
        election_id: Uuid,
    ) -> Result<(), CanonicalError> {
        let left = self
            .groups()?
            .remove_membership(
                &self.identity,
                collection,
                ELECTION_TYPE,
                &election_id.to_string(),
            )
            .await;
        match left {
            Ok(()) | Err(CanonicalError::NotFound { .. }) => Ok(()),
            Err(err) => Err(err),
        }
    }

    async fn eligible_voters(
        &self,
        tenant_id: Uuid,
        groups: &[EligibleGroup],
    ) -> Result<BTreeSet<Uuid>, CanonicalError> {
        let mut chosen = BTreeSet::new();
        for group in groups {
            chosen.extend(self.with_nested(*group).await?);
        }
        let mut members = BTreeSet::new();
        for group in chosen {
            members.extend(self.members(group).await?);
        }
        if members.is_empty() {
            return Ok(members);
        }
        let query = RoleHolderQuery {
            tenant_id: tenant_id.to_string(),
            role: Role::Voter.as_str().to_owned(),
        };
        let voters: BTreeSet<Uuid> = self
            .client::<dyn AccessApi>()?
            .list_role_holders(self.identity.clone(), query)
            .await?
            .user_ids
            .into_iter()
            .collect();
        members.retain(|member| voters.contains(member));
        Ok(members)
    }

    async fn license(&self, tenant_id: Uuid) -> Result<License, CanonicalError> {
        self.licensing()?
            .get_tenant_license(self.identity.clone(), tenant_id)
            .await
    }

    async fn take_unit(
        &self,
        tenant_id: Uuid,
        election_id: Uuid,
    ) -> Result<License, CanonicalError> {
        let election = ActiveElection {
            tenant_id,
            election_id,
        };
        self.licensing()?
            .allocate_active_election(self.identity.clone(), election)
            .await
    }

    async fn return_unit(&self, election_id: Uuid) -> Result<(), CanonicalError> {
        self.licensing()?
            .return_active_election(self.identity.clone(), election_id)
            .await
    }
}
