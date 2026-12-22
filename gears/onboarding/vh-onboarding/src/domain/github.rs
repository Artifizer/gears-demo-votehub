//! Import of the members of a GitHub organization or team (VH-AUTH-010).
//!
//! The administrator's token reads the member list and is dropped with the request. The
//! list stays in memory for the invitations that follow, so a GitHub account is only ever
//! connected to a user as GitHub named it, never as a browser claims. One process serves
//! VoteHub (ADR-0015); after a restart the list is loaded again.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use async_trait::async_trait;
use toolkit_canonical_errors::CanonicalError;
use toolkit_macros::domain_model;
use toolkit_security::SecurityContext;
use uuid::Uuid;
use vh_onboarding_sdk::models::{
    GithubImport, GithubInvitationResult, GithubInvitationStatus, GithubInvitations, GithubInvitee,
    GithubMember, GithubMemberStatus, NewGithubImport, NewGithubInvitations, NewInvitation,
};
use vh_onboarding_sdk::{GithubIdentity, InvitationResourceError, SelfSignupIdpV1};

use super::platform::Platform;
use super::service::{
    SignupService, Violation, email_violation, invalid_invitation, role_violation, split_name,
};

/// Most people one request may invite.
pub const MAX_INVITEES: usize = 50;
/// How long the invitations may take after the list was loaded.
const KEPT: Duration = Duration::from_mins(30);
/// Lists kept at once; the oldest makes room.
const MAX_IMPORTS: usize = 100;

/// Whose members to list.
#[domain_model]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GithubSource {
    /// Organization.
    pub organization: String,
    /// Team, by its slug.
    pub team: Option<String>,
}

/// A member as GitHub describes them.
#[domain_model]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GithubPerson {
    /// Number, username and email.
    pub identity: GithubIdentity,
    /// Whether the email is of a domain the organization has verified. GitHub does not
    /// promise that of the email in a profile.
    pub email_verified: bool,
    /// Name in the profile.
    pub name: Option<String>,
}

/// The members of a [`GithubSource`].
#[domain_model]
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GithubPeople {
    /// Members.
    pub people: Vec<GithubPerson>,
    /// Whether some were left out.
    pub truncated: bool,
}

/// GitHub's member lists.
#[async_trait]
pub trait GithubDirectory: Send + Sync {
    /// The members the owner of `token` may see.
    ///
    /// # Errors
    /// `InvalidArgument` naming the organization, team or token; `ResourceExhausted`;
    /// `ServiceUnavailable`.
    async fn members(
        &self,
        source: &GithubSource,
        token: &str,
    ) -> Result<GithubPeople, CanonicalError>;
}

/// Members by username in lower case.
type People = Arc<HashMap<String, GithubPerson>>;

/// A loaded list, waiting for its invitations.
#[domain_model]
struct Loaded {
    at: Instant,
    owner: Uuid,
    tenant_id: Uuid,
    people: People,
}

/// Imports from GitHub behind [`vh_onboarding_sdk::OnboardingApi`].
#[domain_model]
pub struct GithubImports {
    service: Arc<SignupService>,
    directory: Arc<dyn GithubDirectory>,
    idp: Arc<dyn SelfSignupIdpV1>,
    platform: Arc<dyn Platform>,
    /// Whether this deployment signs in with GitHub.
    sign_in: bool,
    loaded: Mutex<HashMap<Uuid, Loaded>>,
}

impl GithubImports {
    /// Imports whose invitations `service` makes.
    #[must_use]
    pub fn new(
        service: Arc<SignupService>,
        directory: Arc<dyn GithubDirectory>,
        idp: Arc<dyn SelfSignupIdpV1>,
        platform: Arc<dyn Platform>,
        sign_in: bool,
    ) -> Self {
        Self {
            service,
            directory,
            idp,
            platform,
            sign_in,
            loaded: Mutex::new(HashMap::new()),
        }
    }

    /// See [`vh_onboarding_sdk::OnboardingApi::create_github_import`].
    ///
    /// # Errors
    /// `PermissionDenied`, `InvalidArgument`, `ResourceExhausted`, `ServiceUnavailable`.
    pub async fn create(
        &self,
        ctx: &SecurityContext,
        import: NewGithubImport,
    ) -> Result<GithubImport, CanonicalError> {
        let tenant_id = import.tenant_id;
        self.service.authorize_invitation(ctx, tenant_id).await?;
        let token = import.token.trim();
        let source = source(&import)?;
        let mut found = self.directory.members(&source, token).await?;
        found
            .people
            .sort_by_key(|person| person.identity.login.to_lowercase());

        let members = self.known(ctx, tenant_id, &found.people).await?;
        let id = Uuid::new_v4();
        self.keep(
            id,
            Loaded {
                at: Instant::now(),
                owner: ctx.subject_id(),
                tenant_id,
                people: Arc::new(
                    found
                        .people
                        .iter()
                        .map(|p| (p.identity.login.to_lowercase(), p.clone()))
                        .collect(),
                ),
            },
        );
        tracing::info!(%tenant_id, members = found.people.len(), "github members listed");
        Ok(GithubImport {
            id,
            tenant_id,
            members: found
                .people
                .into_iter()
                .zip(members)
                .map(|(person, known)| member(person, known))
                .collect(),
            truncated: found.truncated,
        })
    }

    /// See [`vh_onboarding_sdk::OnboardingApi::invite_github_members`].
    ///
    /// # Errors
    /// `NotFound`, `InvalidArgument`, `PermissionDenied`.
    pub async fn invite(
        &self,
        ctx: &SecurityContext,
        import_id: Uuid,
        invitations: NewGithubInvitations,
    ) -> Result<GithubInvitations, CanonicalError> {
        let (tenant_id, people) = self.find(ctx, import_id)?;
        self.service.authorize_invitation(ctx, tenant_id).await?;
        let mut violations = Vec::new();
        if invitations.people.is_empty() || invitations.people.len() > MAX_INVITEES {
            violations.push(("people", "1 to 50 people at a time", "INVALID_COUNT"));
        }
        role_violation(&invitations.roles, &mut violations);
        if let Some(err) = invalid_invitation(&violations) {
            return Err(err);
        }
        let mut results = Vec::with_capacity(invitations.people.len());
        for invitee in invitations.people {
            let login = invitee.login.clone();
            let (status, github_linked) = match people.get(&login.to_lowercase()) {
                None => (GithubInvitationStatus::Failed, false),
                Some(person) => {
                    let new = NewInvitation {
                        tenant_id,
                        email: invitee.email.clone(),
                        first_name: invitee.first_name.clone(),
                        last_name: invitee.last_name.clone(),
                        roles: invitations.roles.clone(),
                    };
                    match self.service.invite(ctx, new).await {
                        Ok(made) => (
                            GithubInvitationStatus::Invited,
                            self.connect(made.user_id, person, &invitee).await,
                        ),
                        Err(err @ CanonicalError::PermissionDenied { .. }) => return Err(err),
                        Err(CanonicalError::AlreadyExists { .. }) => {
                            (GithubInvitationStatus::AlreadyRegistered, false)
                        }
                        Err(err) => {
                            tracing::warn!(%tenant_id, error = %err, "github member not invited");
                            (GithubInvitationStatus::Failed, false)
                        }
                    }
                }
            };
            results.push(GithubInvitationResult {
                login,
                status,
                github_linked,
            });
        }
        Ok(GithubInvitations { results })
    }

    /// Connects the GitHub account, when the invitation goes to the email GitHub shows for
    /// it: with another email, an administrator could open an account in somebody else's
    /// name and keep access to it. The invitation stands without the connection.
    async fn connect(&self, user_id: Uuid, person: &GithubPerson, invitee: &GithubInvitee) -> bool {
        let address = invitee.email.trim().to_lowercase();
        if !self.sign_in || person.identity.email.as_deref() != Some(address.as_str()) {
            return false;
        }
        let connected = async {
            self.idp.link_github(user_id, &person.identity).await?;
            if person.email_verified {
                self.idp.mark_verified(user_id).await?;
            }
            Ok::<_, CanonicalError>(())
        };
        match connected.await {
            Ok(()) => true,
            Err(err) => {
                tracing::warn!(%user_id, error = %err, "github account not connected");
                false
            }
        }
    }

    /// Who of `people` is a user the caller administers.
    async fn known(
        &self,
        ctx: &SecurityContext,
        tenant_id: Uuid,
        people: &[GithubPerson],
    ) -> Result<Vec<bool>, CanonicalError> {
        let addresses = self.platform.user_addresses(ctx, tenant_id).await?;
        let here = |person: &GithubPerson| {
            let email = person.identity.email.as_ref();
            email.is_some_and(|email| addresses.contains(email))
        };
        let others: Vec<GithubIdentity> = people
            .iter()
            .filter(|person| !here(person))
            .map(|person| person.identity.clone())
            .collect();
        let tenants = self.idp.tenants_of(&others).await?;
        // A user of another organization is not named as one.
        let mut checked = HashSet::new();
        let mut administered = HashSet::new();
        for tenant in tenants.iter().flatten().copied() {
            if !checked.insert(tenant) {
                continue;
            }
            match self.service.authorize_invitation(ctx, tenant).await {
                Ok(()) => {
                    administered.insert(tenant);
                }
                Err(CanonicalError::PermissionDenied { .. }) => {}
                Err(err) => return Err(err),
            }
        }
        let mut tenants = tenants.into_iter();
        Ok(people
            .iter()
            .map(|person| {
                here(person)
                    || tenants
                        .next()
                        .flatten()
                        .is_some_and(|tenant| administered.contains(&tenant))
            })
            .collect())
    }

    fn keep(&self, id: Uuid, list: Loaded) {
        let mut loaded = self.loaded.lock().unwrap_or_else(PoisonError::into_inner);
        loaded.retain(|_, kept| kept.at.elapsed() < KEPT);
        if loaded.len() >= MAX_IMPORTS {
            let oldest = loaded.iter().min_by_key(|(_, kept)| kept.at);
            if let Some(oldest) = oldest.map(|(id, _)| *id) {
                loaded.remove(&oldest);
            }
        }
        loaded.insert(id, list);
    }

    fn find(&self, ctx: &SecurityContext, id: Uuid) -> Result<(Uuid, People), CanonicalError> {
        let loaded = self.loaded.lock().unwrap_or_else(PoisonError::into_inner);
        loaded
            .get(&id)
            .filter(|kept| kept.owner == ctx.subject_id() && kept.at.elapsed() < KEPT)
            .map(|kept| (kept.tenant_id, Arc::clone(&kept.people)))
            .ok_or_else(|| {
                InvitationResourceError::not_found(
                    "the member list is no longer available, load it again",
                )
                .with_resource(id.to_string())
                .create()
            })
    }
}

/// The error for one field of the request.
#[must_use]
pub fn refused(field: &'static str, text: &'static str, reason: &'static str) -> CanonicalError {
    InvitationResourceError::invalid_argument()
        .with_field_violation(field, text, reason)
        .create()
}

fn source(import: &NewGithubImport) -> Result<GithubSource, CanonicalError> {
    let organization = import.organization.trim();
    let team = import.team.as_deref().map(str::trim);
    let team = team.filter(|team| !team.is_empty());
    let name = |value: &str, max: usize, extra: &str| {
        (1..=max).contains(&value.len())
            && value
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || extra.contains(c))
    };
    let mut violations: Vec<Violation> = Vec::new();
    if !name(organization, 39, "-_") {
        violations.push((
            "organization",
            "the organization as in github.com/<organization>",
            "INVALID_NAME",
        ));
    }
    if team.is_some_and(|team| !name(team, 255, "-_.")) {
        violations.push((
            "team",
            "the team as in github.com/orgs/<organization>/teams/<team>",
            "INVALID_NAME",
        ));
    }
    let token = import.token.trim();
    if token.is_empty() || token.chars().any(|c| !c.is_ascii_graphic()) {
        violations.push(("token", "a GitHub token is required", "REQUIRED"));
    }
    match invalid_invitation(&violations) {
        Some(err) => Err(err),
        None => Ok(GithubSource {
            organization: organization.to_owned(),
            team: team.map(str::to_owned),
        }),
    }
}

/// The email to invite, from those GitHub shows: one of a domain the organization has
/// verified before the one in the profile. Returns whether it is verified.
#[must_use]
pub fn best_email(verified: &[String], profile: &str) -> Option<(String, bool)> {
    let usable = |email: &str| {
        let email = email.trim().to_lowercase();
        let mut violations = Vec::new();
        email_violation(&email, &mut violations);
        // GitHub's own stand-in addresses receive no mail.
        (violations.is_empty() && !email.ends_with("noreply.github.com")).then_some(email)
    };
    verified
        .iter()
        .find_map(|email| usable(email))
        .map(|email| (email, true))
        .or_else(|| usable(profile).map(|email| (email, false)))
}

fn member(person: GithubPerson, known: bool) -> GithubMember {
    let name = person.name.as_deref().map(str::trim);
    let name = name.filter(|name| !name.is_empty());
    let (first_name, last_name) = split_name(name.unwrap_or(&person.identity.login));
    GithubMember {
        first_name,
        last_name,
        login: person.identity.login,
        email: person.identity.email,
        status: if known {
            GithubMemberStatus::Member
        } else {
            GithubMemberStatus::Uninvited
        },
    }
}
