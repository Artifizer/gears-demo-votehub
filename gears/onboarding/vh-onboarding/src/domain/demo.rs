//! Demo data: organizations, faculties, users, groups, roles, plans, elections and ballots
//! of the demo scenario, created through the same platform calls as a sign-up. Loading is
//! idempotent: what exists is kept, so an edited demo survives a restart.

use std::sync::Arc;

use anyhow::Context;
use chrono::{DateTime, Duration, Utc};
use toolkit_canonical_errors::CanonicalError;
use toolkit_security::SecurityContext;
use uuid::Uuid;
use vh_access_sdk::models::{NewRoleAssignment, PrincipalKind};
use vh_elections_sdk::models::{ElectionStatus, EligibleGroup, NewElection, Quorum, QuorumKind};
use vh_onboarding_sdk::SelfSignupIdpV1;

use super::demo_votes::{self, Release, Voters};
use super::platform::{GroupKind, NewGroup, NewTenant, NewUser, Platform};
use super::service::service_context;
use crate::config::OnboardingConfig;
use crate::demo_data::{DemoData, DemoElection, DemoOrganization, DemoRole, DemoStage};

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
    let mut releases = Vec::new();
    for organization in &data.organizations {
        let due = load_organization(organization, data, config, platform, idp)
            .await
            .with_context(|| format!("demo organization {}", organization.name))?;
        releases.extend(due);
    }
    // Last, so that the wait for Results Engine is one for all.
    for release in &releases {
        demo_votes::release(release, platform)
            .await
            .context("demo results")?;
    }
    Ok(())
}

async fn load_organization(
    organization: &DemoOrganization,
    data: &DemoData,
    config: &OnboardingConfig,
    platform: &Arc<dyn Platform>,
    idp: &Arc<dyn SelfSignupIdpV1>,
) -> anyhow::Result<Vec<Release>> {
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
            kind: GroupKind::Users,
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
    let (voters, users_created) = load_users(
        organization,
        &data.password,
        (&root, &inside),
        platform,
        idp,
    )
    .await?;
    let (elections_created, releases) =
        load_elections(organization, &voters, (&root, &inside), platform).await?;
    tracing::info!(tenant_id = %organization.id, users_created, elections_created, "demo organization ready");
    Ok(releases)
}

/// Creates the collections and elections that do not exist and takes the elections to
/// their stage; returns how many were created, and the results left to release.
async fn load_elections(
    organization: &DemoOrganization,
    voters: &Voters,
    (root, inside): (&SecurityContext, &SecurityContext),
    platform: &Arc<dyn Platform>,
) -> Result<(usize, Vec<Release>), CanonicalError> {
    for collection in &organization.collections {
        let new = NewGroup {
            kind: GroupKind::Elections,
            id: collection.id,
            tenant_id: organization.id,
            parent_id: None,
            name: collection.name.clone(),
        };
        platform.ensure_group(inside, new).await?;
    }
    let mut created = 0_usize;
    let mut releases = Vec::new();
    for election in &organization.elections {
        let found = platform
            .find_election(root, election.tenant_id, &election.title)
            .await?;
        let (id, status) = if let Some(found) = found {
            found
        } else {
            created += 1;
            load_election(election, root, platform).await?
        };
        let manager = organization.manager.as_deref();
        let due = demo_votes::vote_and_close(election, (id, status), voters, manager, platform);
        releases.extend(due.await?);
    }
    Ok((created, releases))
}

/// Creates an election and takes it as far as voters are not needed.
async fn load_election(
    election: &DemoElection,
    root: &SecurityContext,
    platform: &Arc<dyn Platform>,
) -> Result<(Uuid, ElectionStatus), CanonicalError> {
    let id = platform
        .create_election(root, definition(election, Utc::now()))
        .await?;
    let (status, taken) = match election.stage {
        DemoStage::Draft => (ElectionStatus::Draft, Ok(())),
        DemoStage::Scheduled => (
            ElectionStatus::Scheduled,
            platform.schedule_election(root, id).await,
        ),
        DemoStage::Open | DemoStage::Closed | DemoStage::Released => {
            (ElectionStatus::Open, platform.open_election(root, id).await)
        }
    };
    if let Err(err) = taken {
        // A draft in its place would be taken for complete at the next attempt.
        platform.delete_election(root, id).await?;
        return Err(err);
    }
    Ok((id, status))
}

fn definition(election: &DemoElection, now: DateTime<Utc>) -> NewElection {
    let after = |hours: u32| now + Duration::hours(i64::from(hours));
    let include_subgroups = true;
    NewElection {
        owner_tenant_id: Some(election.tenant_id),
        collection_group_id: Some(election.collection_id),
        title: election.title.clone(),
        description: election.description.clone(),
        kind: election.kind,
        secrecy: election.secrecy,
        opens_at: after(election.opens_in_hours),
        closes_at: after(election.closes_in_hours),
        quorum: Quorum {
            kind: if election.quorum_percent.is_some() {
                QuorumKind::Percent
            } else {
                QuorumKind::None
            },
            value: election.quorum_percent,
        },
        results_visibility: election.results_visibility,
        eligible_groups: election
            .groups
            .iter()
            .map(|&group_id| EligibleGroup {
                group_id,
                include_subgroups,
            })
            .collect(),
        questions: election.questions.clone(),
    }
}

/// Creates the users that do not exist; returns all of them, and how many are new.
async fn load_users(
    organization: &DemoOrganization,
    password: &str,
    (root, inside): (&SecurityContext, &SecurityContext),
    platform: &Arc<dyn Platform>,
    idp: &Arc<dyn SelfSignupIdpV1>,
) -> Result<(Voters, usize), CanonicalError> {
    let mut created = 0_usize;
    let mut voters = Voters::new();
    for user in &organization.users {
        let found = platform
            .find_user(root, user.tenant_id, &user.username)
            .await?;
        if let Some(id) = found {
            voters.insert(user.username.clone(), (id, user.tenant_id));
            continue;
        }
        let new = NewUser {
            username: user.username.clone(),
            email: user.email.clone(),
            first_name: user.first_name.clone(),
            last_name: user.last_name.clone(),
            password: user.sign_in.then(|| password.to_owned()),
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
        voters.insert(user.username.clone(), (id, user.tenant_id));
    }
    Ok((voters, created))
}

fn assignment(role: DemoRole, kind: PrincipalKind, principal_id: Uuid) -> NewRoleAssignment {
    NewRoleAssignment {
        tenant_id: role.tenant_id,
        role: role.role,
        principal_kind: kind,
        principal_id,
        collection_id: None,
    }
}
