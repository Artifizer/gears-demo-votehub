//! Demo data: organizations, faculties, users, groups, roles and plans of the demo
//! scenario, created through the same platform calls as a sign-up. Loading is
//! idempotent: what exists is kept, so an edited demo survives a restart.

use std::sync::Arc;

use anyhow::Context;
use toolkit_canonical_errors::CanonicalError;
use toolkit_security::SecurityContext;
use uuid::Uuid;
use vh_access_sdk::models::{NewRoleAssignment, PrincipalKind};
use vh_onboarding_sdk::SelfSignupIdpV1;

use super::platform::{NewGroup, NewTenant, NewUser, Platform};
use super::service::service_context;
use crate::config::OnboardingConfig;
use crate::demo_data::{DemoData, DemoOrganization, DemoRole};

/// Creates what the file lists and the platform does not have yet.
///
/// # Errors
/// The first step that failed; a restart continues from there.
pub async fn load(
    data: &DemoData,
    config: &OnboardingConfig,
    platform: &Arc<dyn Platform>,
    idp: &Arc<dyn SelfSignupIdpV1>,
) -> anyhow::Result<()> {
    for organization in &data.organizations {
        load_organization(organization, data, config, platform, idp)
            .await
            .with_context(|| format!("demo organization {}", organization.name))?;
    }
    Ok(())
}

async fn load_organization(
    organization: &DemoOrganization,
    data: &DemoData,
    config: &OnboardingConfig,
    platform: &Arc<dyn Platform>,
    idp: &Arc<dyn SelfSignupIdpV1>,
) -> anyhow::Result<()> {
    let root = service_context(config, config.root_tenant_id)?;
    // Groups and plans belong to the tenant of the caller's context.
    let inside = service_context(config, organization.id)?;

    if !platform.tenant_exists(&root, organization.id).await? {
        let tenant = NewTenant {
            id: organization.id,
            parent_id: config.root_tenant_id,
            name: organization.name.clone(),
            organization: true,
            admin_user_id: None,
        };
        platform.create_tenant(&root, tenant).await?;
        platform.change_plan(&inside, organization.plan).await?;
    }
    for department in &organization.departments {
        if !platform.tenant_exists(&root, department.id).await? {
            let tenant = NewTenant {
                id: department.id,
                parent_id: organization.id,
                name: department.name.clone(),
                organization: false,
                admin_user_id: None,
            };
            platform.create_tenant(&root, tenant).await?;
        }
    }
    for group in &organization.groups {
        let new = NewGroup {
            id: group.id,
            tenant_id: organization.id,
            parent_id: group.parent_id,
            name: group.name.clone(),
        };
        platform.ensure_group(&inside, new).await?;
        for role in &group.roles {
            let assignment = assignment(*role, PrincipalKind::Group, group.id);
            platform.assign_role(&root, assignment).await?;
        }
    }
    let users_created = load_users(
        organization,
        &data.password,
        (&root, &inside),
        platform,
        idp,
    )
    .await?;
    tracing::info!(tenant_id = %organization.id, users_created, "demo organization ready");
    Ok(())
}

/// Creates the users that do not exist; returns how many.
async fn load_users(
    organization: &DemoOrganization,
    password: &str,
    (root, inside): (&SecurityContext, &SecurityContext),
    platform: &Arc<dyn Platform>,
    idp: &Arc<dyn SelfSignupIdpV1>,
) -> Result<usize, CanonicalError> {
    let mut created = 0_usize;
    for user in &organization.users {
        let found = platform
            .find_user(root, user.tenant_id, &user.username)
            .await?;
        if found.is_some() {
            continue;
        }
        let new = NewUser {
            username: user.username.clone(),
            email: user.email.clone(),
            first_name: user.first_name.clone(),
            last_name: user.last_name.clone(),
            password: Some(password.to_owned()),
        };
        let id = platform.create_user(root, user.tenant_id, new).await?;
        created += 1;
        let equip = async {
            idp.mark_verified(id).await?;
            for role in &user.roles {
                platform
                    .assign_role(root, assignment(*role, PrincipalKind::User, id))
                    .await?;
            }
            for group in &user.groups {
                platform.ensure_member(inside, *group, id).await?;
            }
            Ok::<_, CanonicalError>(())
        };
        if let Err(err) = equip.await {
            // A user without the roles would be taken for complete at the next start.
            platform.delete_user(root, user.tenant_id, id).await?;
            return Err(err);
        }
    }
    Ok(created)
}

fn assignment(role: DemoRole, kind: PrincipalKind, principal_id: Uuid) -> NewRoleAssignment {
    NewRoleAssignment {
        tenant_id: role.tenant_id,
        role: role.role,
        principal_kind: kind,
        principal_id,
    }
}
