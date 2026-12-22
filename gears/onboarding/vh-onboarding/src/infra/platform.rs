//! [`Platform`] on Account Management, Resource Group, Access, Licensing, Election Manager
//! and Ballot Box, looked up in the `ClientHub` at each use.

use std::collections::HashSet;
use std::sync::Arc;

use account_management_sdk::AccountManagementClient;
use account_management_sdk::gts::{USER_GROUP_RG_TYPE_CODE, USER_RESOURCE_TYPE};
use account_management_sdk::idp_user::{
    IdpNewUser, IdpUserFilterField, IdpUserPagination, ListUsersQuery,
};
use account_management_sdk::tenant::CreateTenantRequest;
use async_trait::async_trait;
use resource_group_sdk::{CreateGroupRequest, ResourceGroupClient};
use serde_json::json;
use toolkit::client_hub::ClientHub;
use toolkit_canonical_errors::CanonicalError;
use toolkit_gts::gts_id;
use toolkit_odata::filter::{FilterNode, FilterOp, ODataValue};
use toolkit_security::SecurityContext;
use uuid::Uuid;
use vh_access_sdk::AccessApi;
use vh_access_sdk::models::NewRoleAssignment;
use vh_ballot_box_sdk::BallotBoxApi;
use vh_ballot_box_sdk::models::{BallotForm, NewBallot};
use vh_elections_sdk::ElectionsApi;
use vh_elections_sdk::gts::COLLECTION_GROUP_TYPE;
use vh_elections_sdk::models::{ElectionStatus, ListQuery, NewElection};
use vh_licensing_sdk::LicensingApi;
use vh_licensing_sdk::models::{NewAccount, PlanChange, PlanId};

use crate::domain::platform::{GroupKind, NewGroup, NewTenant, NewUser, Platform};

const ORGANIZATION: &str = gts_id!("cf.core.am.tenant_type.v1~vh.votehub.admin.organization.v1~");
const DEPARTMENT: &str = gts_id!("cf.core.am.tenant_type.v1~vh.votehub.admin.department.v1~");

/// The gears of this process.
pub struct HubPlatform(pub Arc<ClientHub>);

impl HubPlatform {
    fn get<T: ?Sized + Send + Sync + 'static>(&self) -> Result<Arc<T>, CanonicalError> {
        self.0.get::<T>().map_err(|err| {
            tracing::error!(error = %err, "onboarding dependency");
            CanonicalError::service_unavailable().create()
        })
    }
}

#[async_trait]
impl Platform for HubPlatform {
    async fn tenant_exists(&self, ctx: &SecurityContext, id: Uuid) -> Result<bool, CanonicalError> {
        let accounts = self.get::<dyn AccountManagementClient>()?;
        match accounts.get_tenant(ctx, id).await {
            Ok(_) => Ok(true),
            // Only the service identity asks, and it reaches every tenant: a refusal means
            // the tenant is not in the tree the decision looked at.
            Err(CanonicalError::NotFound { .. } | CanonicalError::PermissionDenied { .. }) => {
                Ok(false)
            }
            Err(err) => Err(err),
        }
    }

    async fn create_tenant(
        &self,
        ctx: &SecurityContext,
        tenant: NewTenant,
    ) -> Result<(), CanonicalError> {
        let kind = if tenant.organization {
            ORGANIZATION
        } else {
            DEPARTMENT
        };
        let mut request = CreateTenantRequest::new(
            tenant.id,
            tenant.parent_id,
            tenant.name,
            gts::GtsTypeId::new(kind),
        )
        .with_self_managed(tenant.organization);
        if let Some(user_id) = tenant.admin_user_id {
            // The Keycloak plugin moves the user into the new tenant.
            request = request.with_provisioning_metadata(json!({
                "mode": "shared",
                "admin_user_id": user_id,
            }));
        }
        self.get::<dyn AccountManagementClient>()?
            .create_tenant(ctx, request)
            .await
            .map(drop)
    }

    async fn delete_tenant(&self, ctx: &SecurityContext, id: Uuid) -> Result<(), CanonicalError> {
        self.get::<dyn AccountManagementClient>()?
            .delete_tenant(ctx, id)
            .await
            .map(drop)
    }

    async fn create_user(
        &self,
        ctx: &SecurityContext,
        tenant_id: Uuid,
        user: NewUser,
    ) -> Result<Uuid, CanonicalError> {
        let mut new = IdpNewUser::new(user.username)
            .with_email(user.email)
            .with_first_name(user.first_name)
            .with_last_name(user.last_name);
        if let Some(password) = user.password {
            new = new.with_password(password, false);
        }
        self.get::<dyn AccountManagementClient>()?
            .create_user(ctx, tenant_id, new)
            .await
            .map(|user| user.id)
    }

    async fn find_user(
        &self,
        ctx: &SecurityContext,
        tenant_id: Uuid,
        username: &str,
    ) -> Result<Option<Uuid>, CanonicalError> {
        let query = ListUsersQuery::default().with_filter(FilterNode::binary(
            IdpUserFilterField::Username,
            FilterOp::Eq,
            ODataValue::String(username.to_owned()),
        ));
        let page = self
            .get::<dyn AccountManagementClient>()?
            .list_users(ctx, tenant_id, query)
            .await?;
        Ok(page
            .items
            .into_iter()
            .find(|user| user.username == username)
            .map(|user| user.id))
    }

    async fn user_addresses(
        &self,
        ctx: &SecurityContext,
        tenant_id: Uuid,
    ) -> Result<HashSet<String>, CanonicalError> {
        let accounts = self.get::<dyn AccountManagementClient>()?;
        let mut addresses = HashSet::new();
        let mut cursor = None;
        loop {
            let pagination =
                IdpUserPagination::new(IdpUserPagination::MAX_TOP, cursor).map_err(|err| {
                    tracing::error!(error = %err, "user list paging");
                    CanonicalError::internal("the users could not be listed").create()
                })?;
            let page = accounts
                .list_users(ctx, tenant_id, ListUsersQuery::new(pagination))
                .await?;
            for user in page.items {
                addresses.extend(user.email.map(|email| email.to_lowercase()));
                addresses.insert(user.username.to_lowercase());
            }
            cursor = page.page_info.next_cursor;
            if cursor.is_none() {
                return Ok(addresses);
            }
        }
    }

    async fn delete_user(
        &self,
        ctx: &SecurityContext,
        tenant_id: Uuid,
        user_id: Uuid,
    ) -> Result<(), CanonicalError> {
        self.get::<dyn AccountManagementClient>()?
            .delete_user(ctx, tenant_id, user_id)
            .await
            .map(drop)
    }

    async fn assign_role(
        &self,
        ctx: &SecurityContext,
        assignment: NewRoleAssignment,
    ) -> Result<(), CanonicalError> {
        self.get::<dyn AccessApi>()?
            .assign_role(ctx.clone(), assignment)
            .await
            .map(drop)
    }

    async fn license(&self, ctx: &SecurityContext, account_id: Uuid) -> Result<(), CanonicalError> {
        self.get::<dyn LicensingApi>()?
            .provision_account(ctx.clone(), NewAccount { account_id })
            .await
            .map(drop)
    }

    async fn change_plan(&self, ctx: &SecurityContext, plan: PlanId) -> Result<(), CanonicalError> {
        self.get::<dyn LicensingApi>()?
            .change_plan(ctx.clone(), PlanChange { plan })
            .await
            .map(drop)
    }

    async fn ensure_group(
        &self,
        ctx: &SecurityContext,
        group: NewGroup,
    ) -> Result<(), CanonicalError> {
        let groups = self.get::<dyn ResourceGroupClient>()?;
        match groups.get_group(ctx, group.id).await {
            Ok(_) => return Ok(()),
            Err(CanonicalError::NotFound { .. }) => {}
            Err(err) => return Err(err),
        }
        let code = match group.kind {
            GroupKind::Users => USER_GROUP_RG_TYPE_CODE,
            GroupKind::Elections => COLLECTION_GROUP_TYPE,
        };
        let request = CreateGroupRequest::new(code, group.name)
            .with_id(Some(group.id))
            .with_parent_id(group.parent_id);
        let created = groups.create_group(ctx, request).await?;
        if created.hierarchy.tenant_id == group.tenant_id {
            Ok(())
        } else {
            Err(CanonicalError::internal("the group landed in another tenant").create())
        }
    }

    async fn find_election(
        &self,
        ctx: &SecurityContext,
        tenant_id: Uuid,
        title: &str,
    ) -> Result<Option<(Uuid, ElectionStatus)>, CanonicalError> {
        let title = title.replace('\'', "''");
        let query = ListQuery {
            filter: Some(format!(
                "owner_tenant_id eq {tenant_id} and title eq '{title}'"
            )),
            limit: Some(1),
            ..ListQuery::default()
        };
        let page = self
            .get::<dyn ElectionsApi>()?
            .list_elections(ctx.clone(), query)
            .await?;
        Ok(page.items.first().map(|found| (found.id, found.status)))
    }

    async fn create_election(
        &self,
        ctx: &SecurityContext,
        election: NewElection,
    ) -> Result<Uuid, CanonicalError> {
        self.get::<dyn ElectionsApi>()?
            .create_election(ctx.clone(), election)
            .await
            .map(|election| election.id)
    }

    async fn schedule_election(
        &self,
        ctx: &SecurityContext,
        id: Uuid,
    ) -> Result<(), CanonicalError> {
        self.get::<dyn ElectionsApi>()?
            .schedule_election(ctx.clone(), id)
            .await
            .map(drop)
    }

    async fn open_election(&self, ctx: &SecurityContext, id: Uuid) -> Result<(), CanonicalError> {
        self.get::<dyn ElectionsApi>()?
            .open_election(ctx.clone(), id)
            .await
            .map(drop)
    }

    async fn close_election(&self, ctx: &SecurityContext, id: Uuid) -> Result<(), CanonicalError> {
        self.get::<dyn ElectionsApi>()?
            .close_election(ctx.clone(), id)
            .await
            .map(drop)
    }

    async fn release_election(
        &self,
        ctx: &SecurityContext,
        id: Uuid,
    ) -> Result<(), CanonicalError> {
        self.get::<dyn ElectionsApi>()?
            .release_election(ctx.clone(), id)
            .await
            .map(drop)
    }

    async fn ballot_form(
        &self,
        ctx: &SecurityContext,
        election_id: Uuid,
    ) -> Result<BallotForm, CanonicalError> {
        self.get::<dyn BallotBoxApi>()?
            .get_ballot_form(ctx.clone(), election_id)
            .await
    }

    async fn cast_ballot(
        &self,
        ctx: &SecurityContext,
        election_id: Uuid,
        ballot: NewBallot,
    ) -> Result<(), CanonicalError> {
        self.get::<dyn BallotBoxApi>()?
            .cast_ballot(ctx.clone(), election_id, ballot)
            .await
            .map(drop)
    }

    async fn delete_election(&self, ctx: &SecurityContext, id: Uuid) -> Result<(), CanonicalError> {
        self.get::<dyn ElectionsApi>()?
            .delete_election(ctx.clone(), id)
            .await
    }

    async fn ensure_member(
        &self,
        ctx: &SecurityContext,
        group_id: Uuid,
        user_id: Uuid,
    ) -> Result<(), CanonicalError> {
        let added = self
            .get::<dyn ResourceGroupClient>()?
            .add_membership(ctx, group_id, USER_RESOURCE_TYPE, &user_id.to_string())
            .await;
        match added {
            Ok(_) | Err(CanonicalError::AlreadyExists { .. }) => Ok(()),
            Err(err) => Err(err),
        }
    }
}
