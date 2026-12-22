//! Sign-up and invitations.
//!
//! The sign-up routes are anonymous, so no PEP call is made for the caller; Onboarding
//! acts with its own service identity (docs/arch/authorization.md §4). A sign-up creates
//! the organization, its first user, the user's roles and the licence; when a step
//! fails, the steps before it are undone. Passwords go straight to the identity provider
//! and are neither stored nor logged.

use std::sync::Arc;
use std::time::Instant;

use authz_resolver_sdk::{PolicyEnforcer, ResourceType};
use toolkit_canonical_errors::CanonicalError;
use toolkit_macros::domain_model;
use toolkit_security::SecurityContext;
use uuid::Uuid;
use vh_access_sdk::models::{NewRoleAssignment, PrincipalKind, Role};
use vh_gear_support::pep::{ACCESS_DENIED, RESOURCE_PROPERTIES};
use vh_onboarding_sdk::gts::{INVITATION_TYPE, actions};
use vh_onboarding_sdk::models::{
    Invitation, NewInvitation, NewSignup, SignupAccepted, SignupConfig, SignupStatus, SocialSignup,
};
use vh_onboarding_sdk::{InvitationResourceError, SelfSignupIdpV1, SignupResourceError};

use super::limiter::RateLimiter;
use super::platform::{NewTenant, NewUser, Platform};
use crate::config::OnboardingConfig;

/// Shortest accepted password, as in the realm's password policy.
pub const MIN_PASSWORD_CHARS: usize = 12;
/// Longest organization or person name.
pub const MAX_NAME_CHARS: usize = 120;
/// Roles of the first user of an organization (DESIGN §6.5).
const FOUNDER_ROLES: [Role; 3] = [Role::TenantAdmin, Role::ElectionManager, Role::Voter];

/// PEP descriptor of an invitation.
pub const INVITATION: ResourceType =
    ResourceType::from_static(INVITATION_TYPE, RESOURCE_PROPERTIES);

pub(super) type Violation = (&'static str, &'static str, &'static str);

/// Onboarding operations behind [`vh_onboarding_sdk::OnboardingApi`].
#[domain_model]
pub struct SignupService {
    config: OnboardingConfig,
    enforcer: PolicyEnforcer,
    idp: Arc<dyn SelfSignupIdpV1>,
    platform: Arc<dyn Platform>,
    per_email: RateLimiter,
}

impl SignupService {
    /// A service with a validated `config`.
    #[must_use]
    pub fn new(
        config: OnboardingConfig,
        enforcer: PolicyEnforcer,
        idp: Arc<dyn SelfSignupIdpV1>,
        platform: Arc<dyn Platform>,
    ) -> Self {
        let per_email = RateLimiter::new(config.signups_per_email_per_hour);
        Self {
            config,
            enforcer,
            idp,
            platform,
            per_email,
        }
    }

    /// See [`vh_onboarding_sdk::OnboardingApi::get_signup_config`].
    #[must_use]
    pub fn signup_config(&self) -> SignupConfig {
        SignupConfig {
            self_registration: self.config.allow_self_registration,
            // Also without self-registration: they sign in the users who exist.
            social_providers: self.config.social_providers.clone(),
        }
    }

    /// See [`vh_onboarding_sdk::OnboardingApi::create_signup`].
    ///
    /// # Errors
    /// `FailedPrecondition` when sign-up is off, `InvalidArgument`, `ResourceExhausted`,
    /// `AlreadyExists`, `ServiceUnavailable`.
    pub async fn create(&self, signup: &NewSignup) -> Result<SignupAccepted, CanonicalError> {
        self.ensure_enabled()?;
        let email = signup.email.trim().to_lowercase();
        let mut violations = Vec::new();
        email_violation(&email, &mut violations);
        name_violation("name", &signup.name, &mut violations);
        name_violation("organization", &signup.organization, &mut violations);
        if signup.password.chars().count() < MIN_PASSWORD_CHARS {
            violations.push(("password", "at least 12 characters", "PASSWORD_TOO_SHORT"));
        }
        if let Some(err) = invalid_signup(&violations) {
            return Err(err);
        }
        self.limit(&email)?;

        let ctx = self.service_context()?;
        let organization = Uuid::new_v4();
        self.create_organization(&ctx, organization, &signup.organization, None)
            .await?;
        let (first_name, last_name) = split_name(&signup.name);
        let user = NewUser {
            username: email.clone(),
            email,
            first_name,
            last_name,
            password: Some(signup.password.clone()),
        };
        let result = async {
            let user_id = self.platform.create_user(&ctx, organization, user).await?;
            let finish = async {
                self.equip(&ctx, organization, user_id).await?;
                self.idp.send_verification_email(user_id).await
            };
            if let Err(err) = finish.await {
                self.undo_user(&ctx, organization, user_id).await;
                return Err(err);
            }
            Ok(())
        }
        .await;
        self.finish(
            &ctx,
            organization,
            result,
            SignupStatus::PendingVerification,
        )
        .await
    }

    /// See [`vh_onboarding_sdk::OnboardingApi::complete_social_signup`].
    ///
    /// # Errors
    /// `FailedPrecondition` when sign-up is off, `InvalidArgument`, `ResourceExhausted`,
    /// `AlreadyExists`, the IdP's errors.
    pub async fn complete_social(
        &self,
        signup: &SocialSignup,
    ) -> Result<SignupAccepted, CanonicalError> {
        self.ensure_enabled()?;
        let mut violations = Vec::new();
        if signup.token.is_empty() {
            violations.push(("token", "the access token is required", "REQUIRED"));
        }
        name_violation("organization", &signup.organization, &mut violations);
        if let Some(err) = invalid_signup(&violations) {
            return Err(err);
        }
        let identity = self.idp.identify(&signup.token).await?;
        if identity.tenant_id.is_some() {
            return Err(
                SignupResourceError::already_exists("the user belongs to an organization")
                    .with_resource(identity.user_id.to_string())
                    .create(),
            );
        }
        if !identity.email_verified {
            return Err(precondition(
                "email_verified",
                "the provider did not confirm the email address",
                "EMAIL_NOT_VERIFIED",
            ));
        }
        self.limit(&identity.email.to_lowercase())?;

        let ctx = self.service_context()?;
        let organization = Uuid::new_v4();
        let founder = Some(identity.user_id);
        if let Err(err) = self
            .create_organization(&ctx, organization, &signup.organization, founder)
            .await
        {
            // The user may be bound to it all the same.
            self.undo_binding(organization, identity.user_id).await;
            return Err(err);
        }
        let result = async {
            self.idp
                .join_organization(identity.user_id, organization)
                .await?;
            self.equip(&ctx, organization, identity.user_id).await
        }
        .await;
        if result.is_err() {
            self.undo_binding(organization, identity.user_id).await;
        }
        self.finish(&ctx, organization, result, SignupStatus::Active)
            .await
    }

    /// See [`vh_onboarding_sdk::OnboardingApi::invite_user`].
    ///
    /// # Errors
    /// `PermissionDenied`, `InvalidArgument`, `AlreadyExists`, `ServiceUnavailable`.
    pub async fn invite(
        &self,
        ctx: &SecurityContext,
        invitation: NewInvitation,
    ) -> Result<Invitation, CanonicalError> {
        self.authorize_invitation(ctx, invitation.tenant_id).await?;
        let email = invitation.email.trim().to_lowercase();
        let mut violations = Vec::new();
        email_violation(&email, &mut violations);
        name_violation("first_name", &invitation.first_name, &mut violations);
        name_violation("last_name", &invitation.last_name, &mut violations);
        role_violation(&invitation.roles, &mut violations);
        if let Some(err) = invalid_invitation(&violations) {
            return Err(err);
        }
        let tenant_id = invitation.tenant_id;
        let user = NewUser {
            username: email.clone(),
            email: email.clone(),
            first_name: invitation.first_name.trim().to_owned(),
            last_name: invitation.last_name.trim().to_owned(),
            password: None,
        };
        let user_id = self.platform.create_user(ctx, tenant_id, user).await?;
        let finish = async {
            self.assign(ctx, tenant_id, user_id, &invitation.roles)
                .await?;
            self.idp.send_password_setup_email(user_id).await
        };
        if let Err(err) = finish.await {
            self.undo_user(ctx, tenant_id, user_id).await;
            return Err(err);
        }
        Ok(Invitation {
            user_id,
            tenant_id,
            email,
        })
    }

    /// Whether the caller may invite users to the tenant.
    ///
    /// # Errors
    /// `PermissionDenied`, `ServiceUnavailable`.
    pub async fn authorize_invitation(
        &self,
        ctx: &SecurityContext,
        tenant_id: Uuid,
    ) -> Result<(), CanonicalError> {
        vh_gear_support::pep::authorize_in_tenant(
            &self.enforcer,
            ctx,
            &INVITATION,
            actions::CREATE,
            tenant_id,
            || {
                InvitationResourceError::permission_denied()
                    .with_reason(ACCESS_DENIED)
                    .create()
            },
        )
        .await
        .map(drop)
    }

    /// The context of Onboarding's own service identity.
    ///
    /// # Errors
    /// `Internal` when the configured identity is unusable.
    pub fn service_context(&self) -> Result<SecurityContext, CanonicalError> {
        service_context(&self.config, self.config.root_tenant_id)
    }

    async fn create_organization(
        &self,
        ctx: &SecurityContext,
        id: Uuid,
        name: &str,
        admin_user_id: Option<Uuid>,
    ) -> Result<(), CanonicalError> {
        self.platform
            .create_tenant(
                ctx,
                NewTenant {
                    id,
                    parent_id: self.config.root_tenant_id,
                    name: name.trim().to_owned(),
                    organization: true,
                    admin_user_id,
                },
            )
            .await
    }

    /// The founder's roles and the organization's licence.
    async fn equip(
        &self,
        ctx: &SecurityContext,
        organization: Uuid,
        user_id: Uuid,
    ) -> Result<(), CanonicalError> {
        self.assign(ctx, organization, user_id, &FOUNDER_ROLES)
            .await?;
        self.platform.license(ctx, organization).await
    }

    async fn assign(
        &self,
        ctx: &SecurityContext,
        tenant_id: Uuid,
        user_id: Uuid,
        roles: &[Role],
    ) -> Result<(), CanonicalError> {
        for role in roles {
            let assignment = NewRoleAssignment {
                tenant_id,
                role: *role,
                principal_kind: PrincipalKind::User,
                principal_id: user_id,
                collection_id: None,
            };
            self.platform.assign_role(ctx, assignment).await?;
        }
        Ok(())
    }

    /// Without it the user would belong to a deleted organization and could never sign up.
    async fn undo_binding(&self, tenant_id: Uuid, user_id: Uuid) {
        if let Err(err) = self.idp.leave_organization(user_id, tenant_id).await {
            tracing::error!(%tenant_id, %user_id, error = %err, "could not free the user of a failed sign-up");
        }
    }

    async fn undo_user(&self, ctx: &SecurityContext, tenant_id: Uuid, user_id: Uuid) {
        if let Err(err) = self.platform.delete_user(ctx, tenant_id, user_id).await {
            tracing::error!(%tenant_id, %user_id, error = %err, "could not undo a user creation");
        }
    }

    /// Accepts the sign-up, or removes its organization and passes the error on.
    async fn finish(
        &self,
        ctx: &SecurityContext,
        organization: Uuid,
        result: Result<(), CanonicalError>,
        status: SignupStatus,
    ) -> Result<SignupAccepted, CanonicalError> {
        match result {
            Ok(()) => {
                tracing::info!(tenant_id = %organization, ?status, "organization signed up");
                Ok(SignupAccepted {
                    signup_id: organization,
                    status,
                })
            }
            Err(err) => {
                if let Err(undo) = self.platform.delete_tenant(ctx, organization).await {
                    tracing::error!(tenant_id = %organization, error = %undo, "could not undo a sign-up");
                }
                Err(err)
            }
        }
    }

    fn limit(&self, email: &str) -> Result<(), CanonicalError> {
        if self.per_email.admit(email, Instant::now()) {
            Ok(())
        } else {
            Err(too_many_signups())
        }
    }

    fn ensure_enabled(&self) -> Result<(), CanonicalError> {
        if self.config.allow_self_registration {
            Ok(())
        } else {
            Err(precondition(
                "allow_self_registration",
                "self-registration is switched off in this deployment",
                "SIGNUP_DISABLED",
            ))
        }
    }
}

/// Onboarding's service identity acting in `tenant_id`.
///
/// # Errors
/// `Internal` when the configured identity is unusable.
pub fn service_context(
    config: &OnboardingConfig,
    tenant_id: Uuid,
) -> Result<SecurityContext, CanonicalError> {
    SecurityContext::builder()
        .subject_id(config.service_subject_id)
        .subject_tenant_id(tenant_id)
        .build()
        .map_err(|err| {
            tracing::error!(error = %err, "onboarding service identity");
            CanonicalError::internal("the onboarding service identity is invalid").create()
        })
}

/// The answer to a caller over the rate limit.
#[must_use]
pub fn too_many_signups() -> CanonicalError {
    SignupResourceError::resource_exhausted("too many sign-ups, try again later")
        .with_quota_violation("signups", "sign-ups per hour")
        .create()
}

fn precondition(subject: &'static str, text: &'static str, kind: &'static str) -> CanonicalError {
    SignupResourceError::failed_precondition()
        .with_precondition_violation(subject, text, kind)
        .create()
}

pub(super) fn split_name(name: &str) -> (String, String) {
    let name = name.trim();
    // Keycloak asks for both names at sign-in; a single name stands for both.
    let (first, last) = name
        .rsplit_once(char::is_whitespace)
        .unwrap_or((name, name));
    (first.trim().to_owned(), last.to_owned())
}

pub(super) fn email_violation(email: &str, violations: &mut Vec<Violation>) {
    let valid = email.split_once('@').is_some_and(|(local, domain)| {
        !local.is_empty()
            && domain.contains('.')
            && !domain.starts_with('.')
            && !domain.ends_with('.')
            && !email.contains(char::is_whitespace)
            && !domain.contains('@')
    });
    if !valid {
        violations.push((
            "email",
            "a valid email address is required",
            "INVALID_EMAIL",
        ));
    }
}

pub(super) fn role_violation(roles: &[Role], violations: &mut Vec<Violation>) {
    if roles.iter().any(|role| role.is_product()) {
        violations.push((
            "roles",
            "product roles are assigned by configuration only",
            "PRODUCT_ROLE",
        ));
    }
}

fn name_violation(field: &'static str, value: &str, violations: &mut Vec<Violation>) {
    let chars = value.trim().chars().count();
    if chars == 0 || chars > MAX_NAME_CHARS {
        violations.push((field, "1 to 120 characters are required", "INVALID_NAME"));
    }
}

fn invalid_signup(violations: &[Violation]) -> Option<CanonicalError> {
    let ((field, text, reason), rest) = violations.split_first()?;
    let mut builder =
        SignupResourceError::invalid_argument().with_field_violation(*field, *text, *reason);
    for (field, text, reason) in rest {
        builder = builder.with_field_violation(*field, *text, *reason);
    }
    Some(builder.create())
}

pub(super) fn invalid_invitation(violations: &[Violation]) -> Option<CanonicalError> {
    let ((field, text, reason), rest) = violations.split_first()?;
    let mut builder =
        InvitationResourceError::invalid_argument().with_field_violation(*field, *text, *reason);
    for (field, text, reason) in rest {
        builder = builder.with_field_violation(*field, *text, *reason);
    }
    Some(builder.create())
}

#[cfg(test)]
#[path = "service_tests.rs"]
mod service_tests;
