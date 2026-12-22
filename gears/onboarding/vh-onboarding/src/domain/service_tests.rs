//! The sign-up saga and its compensation, invitations, and the switches around them.

use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use toolkit_canonical_errors::CanonicalError;
use toolkit_security::SecurityContext;
use uuid::Uuid;
use vh_access_sdk::models::{NewRoleAssignment, Role};
use vh_elections_sdk::models::NewElection;
use vh_gear_support::testing::{RecordingPdp, user_context};
use vh_licensing_sdk::models::PlanId;
use vh_onboarding_sdk::models::{
    NewInvitation, NewSignup, SignedInIdentity, SignupStatus, SocialSignup,
};
use vh_onboarding_sdk::{SelfSignupIdpV1, SignupResourceError};

use super::{SignupService, split_name};
use crate::config::OnboardingConfig;
use crate::demo_data::DemoData;
use crate::domain::demo;
use crate::domain::platform::{NewGroup, NewTenant, NewUser, Platform};

const ROOT: Uuid = Uuid::from_u128(1);
const SERVICE: Uuid = Uuid::from_u128(2);
const NEW_USER: Uuid = Uuid::from_u128(3);

/// Records every call; fails the one named in `fail`.
#[derive(Default)]
struct Recorder {
    calls: Mutex<Vec<String>>,
    fail: Option<&'static str>,
    tenant_of_identity: Option<Uuid>,
    unverified: bool,
}

impl Recorder {
    fn note(&self, call: &str, detail: &str) -> Result<(), CanonicalError> {
        self.calls.lock().unwrap().push(format!("{call} {detail}"));
        if self.fail == Some(call) {
            Err(CanonicalError::service_unavailable().create())
        } else {
            Ok(())
        }
    }

    fn calls(&self) -> Vec<String> {
        self.calls.lock().unwrap().clone()
    }

    fn names(&self) -> Vec<String> {
        self.calls()
            .iter()
            .filter_map(|c| c.split(' ').next().map(str::to_owned))
            .collect()
    }
}

#[async_trait]
impl Platform for Recorder {
    async fn tenant_exists(&self, _: &SecurityContext, id: Uuid) -> Result<bool, CanonicalError> {
        let created = format!("create_tenant {id}");
        Ok(self.calls().iter().any(|call| call.starts_with(&created)))
    }
    async fn create_tenant(&self, _: &SecurityContext, t: NewTenant) -> Result<(), CanonicalError> {
        self.note("create_tenant", &format!("{} {:?}", t.id, t.admin_user_id))
    }
    async fn delete_tenant(&self, _: &SecurityContext, _: Uuid) -> Result<(), CanonicalError> {
        self.note("delete_tenant", "")
    }
    async fn create_user(
        &self,
        _: &SecurityContext,
        _: Uuid,
        user: NewUser,
    ) -> Result<Uuid, CanonicalError> {
        self.note("create_user", &format!("{user:?}"))?;
        Ok(NEW_USER)
    }
    async fn find_user(
        &self,
        _: &SecurityContext,
        _: Uuid,
        username: &str,
    ) -> Result<Option<Uuid>, CanonicalError> {
        let needle = format!("username: {username:?}");
        let found = self.calls().iter().any(|call| call.contains(&needle));
        Ok(found.then_some(NEW_USER))
    }
    async fn delete_user(
        &self,
        _: &SecurityContext,
        _: Uuid,
        _: Uuid,
    ) -> Result<(), CanonicalError> {
        self.note("delete_user", "")
    }
    async fn assign_role(
        &self,
        _: &SecurityContext,
        a: NewRoleAssignment,
    ) -> Result<(), CanonicalError> {
        self.note("assign_role", a.role.as_str())
    }
    async fn license(&self, _: &SecurityContext, _: Uuid) -> Result<(), CanonicalError> {
        self.note("license", "")
    }
    async fn change_plan(&self, _: &SecurityContext, _: PlanId) -> Result<(), CanonicalError> {
        self.note("change_plan", "")
    }
    async fn ensure_group(&self, _: &SecurityContext, _: NewGroup) -> Result<(), CanonicalError> {
        Ok(())
    }
    async fn has_election(
        &self,
        _: &SecurityContext,
        _: Uuid,
        title: &str,
    ) -> Result<bool, CanonicalError> {
        let created = format!("create_election {title}");
        Ok(self.calls().contains(&created))
    }
    async fn create_election(
        &self,
        _: &SecurityContext,
        e: NewElection,
    ) -> Result<Uuid, CanonicalError> {
        self.note("create_election", &e.title)?;
        Ok(Uuid::from_u128(4))
    }
    async fn schedule_election(&self, _: &SecurityContext, _: Uuid) -> Result<(), CanonicalError> {
        self.note("schedule_election", "")
    }
    async fn open_election(&self, _: &SecurityContext, _: Uuid) -> Result<(), CanonicalError> {
        self.note("open_election", "")
    }
    async fn delete_election(&self, _: &SecurityContext, _: Uuid) -> Result<(), CanonicalError> {
        self.note("delete_election", "")
    }
    async fn ensure_member(
        &self,
        _: &SecurityContext,
        _: Uuid,
        _: Uuid,
    ) -> Result<(), CanonicalError> {
        self.note("ensure_member", "")
    }
}

#[async_trait]
impl SelfSignupIdpV1 for Recorder {
    async fn identify(&self, token: &str) -> Result<SignedInIdentity, CanonicalError> {
        if token != "valid" {
            return Err(SignupResourceError::permission_denied()
                .with_reason("INVALID_TOKEN")
                .create());
        }
        Ok(SignedInIdentity {
            user_id: NEW_USER,
            email: "ada@example.org".to_owned(),
            email_verified: !self.unverified,
            tenant_id: self.tenant_of_identity,
        })
    }
    async fn send_verification_email(&self, _: Uuid) -> Result<(), CanonicalError> {
        self.note("verification_email", "")
    }
    async fn send_password_setup_email(&self, _: Uuid) -> Result<(), CanonicalError> {
        self.note("password_email", "")
    }
    async fn join_organization(&self, _: Uuid, _: Uuid) -> Result<(), CanonicalError> {
        self.note("join_organization", "")
    }
    async fn leave_organization(&self, _: Uuid, _: Uuid) -> Result<(), CanonicalError> {
        self.note("leave_organization", "")
    }
    async fn mark_verified(&self, _: Uuid) -> Result<(), CanonicalError> {
        self.note("mark_verified", "")
    }
}

fn config() -> OnboardingConfig {
    OnboardingConfig {
        social_providers: vec!["github".to_owned()],
        root_tenant_id: ROOT,
        service_subject_id: SERVICE,
        signups_per_email_per_hour: 2,
        ..OnboardingConfig::default()
    }
}

fn service(platform: &Arc<Recorder>, config: OnboardingConfig) -> SignupService {
    let pdp = RecordingPdp::permitting();
    SignupService::new(config, pdp.enforcer(), platform.clone(), platform.clone())
}

fn valid() -> NewSignup {
    NewSignup {
        email: "Ada@Example.org ".to_owned(),
        name: "Ada Lovelace".to_owned(),
        organization: "Analytical Society".to_owned(),
        password: "correct horse".to_owned(),
    }
}

fn social(token: &str) -> SocialSignup {
    SocialSignup {
        token: token.to_owned(),
        organization: "Analytical Society".to_owned(),
    }
}

#[test]
fn the_config_follows_the_switch() {
    let on = service(&Arc::default(), config()).signup_config();
    assert!(on.self_registration);
    assert_eq!(on.social_providers, ["github"]);
    let off = OnboardingConfig {
        allow_self_registration: false,
        ..config()
    };
    let off = service(&Arc::default(), off).signup_config();
    assert!(!off.self_registration);
    assert!(off.social_providers.is_empty());
}

#[tokio::test]
async fn a_signup_creates_the_organization_its_admin_and_the_licence() {
    let platform = Arc::<Recorder>::default();
    let accepted = service(&platform, config()).create(&valid()).await.unwrap();
    assert_eq!(accepted.status, SignupStatus::PendingVerification);
    assert_eq!(
        platform.names(),
        [
            "create_tenant",
            "create_user",
            "assign_role",
            "assign_role",
            "assign_role",
            "license",
            "verification_email",
        ]
    );
    let calls = platform.calls().join("\n");
    assert!(calls.contains("ada@example.org"), "{calls}");
    assert!(!calls.contains("correct horse"), "the password leaked");
}

#[tokio::test]
async fn a_failed_step_undoes_the_ones_before_it() {
    for (step, undone) in [
        ("create_user", vec!["delete_tenant"]),
        ("license", vec!["delete_user", "delete_tenant"]),
        ("verification_email", vec!["delete_user", "delete_tenant"]),
    ] {
        let platform = Arc::new(Recorder {
            fail: Some(step),
            ..Recorder::default()
        });
        let result = service(&platform, config()).create(&valid()).await;
        assert!(result.is_err(), "{step}");
        let names = platform.names();
        assert!(
            names.ends_with(&undone.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>()),
            "{step}: {names:?}"
        );
    }
}

#[tokio::test]
async fn an_invalid_signup_names_every_field_and_creates_nothing() {
    let platform = Arc::<Recorder>::default();
    let signup = NewSignup {
        email: "not-an-email".to_owned(),
        name: " ".to_owned(),
        organization: String::new(),
        password: "tooshort".to_owned(),
    };
    let result = service(&platform, config()).create(&signup).await;
    let Err(error @ CanonicalError::InvalidArgument { .. }) = result else {
        panic!("{result:?}");
    };
    let text = format!("{error:?}");
    for field in ["email", "name", "organization", "password"] {
        assert!(text.contains(field), "{field} missing in {text}");
    }
    assert!(!text.contains("tooshort"), "the password leaked: {text}");
    assert!(platform.calls().is_empty());
}

#[tokio::test]
async fn sign_up_can_be_switched_off_and_is_limited_per_address() {
    let off = OnboardingConfig {
        allow_self_registration: false,
        ..config()
    };
    let result = service(&Arc::default(), off).create(&valid()).await;
    assert!(
        matches!(result, Err(CanonicalError::FailedPrecondition { .. })),
        "{result:?}"
    );
    let service = service(&Arc::default(), config());
    service.create(&valid()).await.unwrap();
    service.create(&valid()).await.unwrap();
    let third = service.create(&valid()).await;
    assert!(
        matches!(third, Err(CanonicalError::ResourceExhausted { .. })),
        "{third:?}"
    );
}

#[tokio::test]
async fn a_social_signup_binds_the_signed_in_user() {
    let platform = Arc::<Recorder>::default();
    let service = service(&platform, config());
    let accepted = service.complete_social(&social("valid")).await.unwrap();
    assert_eq!(accepted.status, SignupStatus::Active);
    assert!(platform.calls()[0].contains(&NEW_USER.to_string()));
    let names = platform.names();
    assert!(names.contains(&"join_organization".to_owned()), "{names:?}");
    assert!(!names.contains(&"create_user".to_owned()), "{names:?}");
    assert!(service.complete_social(&social("forged")).await.is_err());
}

#[tokio::test]
async fn a_failed_social_signup_frees_the_user_for_another_try() {
    for (step, undone) in [
        ("create_tenant", vec!["leave_organization"]),
        (
            "join_organization",
            vec!["leave_organization", "delete_tenant"],
        ),
        ("license", vec!["leave_organization", "delete_tenant"]),
    ] {
        let platform = Arc::new(Recorder {
            fail: Some(step),
            ..Recorder::default()
        });
        let result = service(&platform, config())
            .complete_social(&social("valid"))
            .await;
        assert!(result.is_err(), "{step}");
        let names = platform.names();
        let tail = &names[names.len() - undone.len()..];
        assert_eq!(tail, undone, "{step}: {names:?}");
    }
}

#[tokio::test]
async fn a_social_signup_needs_a_confirmed_address_and_no_organization() {
    let member = Arc::new(Recorder {
        tenant_of_identity: Some(ROOT),
        ..Recorder::default()
    });
    let result = service(&member, config())
        .complete_social(&social("valid"))
        .await;
    assert!(
        matches!(result, Err(CanonicalError::AlreadyExists { .. })),
        "{result:?}"
    );
    let unverified = Arc::new(Recorder {
        unverified: true,
        ..Recorder::default()
    });
    let result = service(&unverified, config())
        .complete_social(&social("valid"))
        .await;
    assert!(
        matches!(result, Err(CanonicalError::FailedPrecondition { .. })),
        "{result:?}"
    );
    assert!(member.calls().is_empty() && unverified.calls().is_empty());
}

fn invitation(roles: Vec<Role>) -> NewInvitation {
    NewInvitation {
        tenant_id: ROOT,
        email: "bob@example.org".to_owned(),
        first_name: "Bob".to_owned(),
        last_name: "Builder".to_owned(),
        roles,
    }
}

#[tokio::test]
async fn an_invited_user_gets_the_roles_and_a_password_link() {
    let platform = Arc::<Recorder>::default();
    let made = service(&platform, config())
        .invite(&user_context(), invitation(vec![Role::Voter]))
        .await
        .unwrap();
    assert_eq!(made.user_id, NEW_USER);
    assert_eq!(
        platform.names(),
        ["create_user", "assign_role", "password_email"]
    );
}

#[tokio::test]
async fn an_invitation_without_its_email_is_undone() {
    let platform = Arc::new(Recorder {
        fail: Some("password_email"),
        ..Recorder::default()
    });
    let result = service(&platform, config())
        .invite(&user_context(), invitation(vec![]))
        .await;
    assert!(result.is_err());
    assert_eq!(platform.names().last().unwrap(), "delete_user");
}

#[tokio::test]
async fn an_invitation_is_refused_without_the_permission_or_with_a_product_role() {
    let platform = Arc::<Recorder>::default();
    let denied = SignupService::new(
        config(),
        RecordingPdp::denying().enforcer(),
        platform.clone(),
        platform.clone(),
    )
    .invite(&user_context(), invitation(vec![]))
    .await;
    assert!(
        matches!(denied, Err(CanonicalError::PermissionDenied { .. })),
        "{denied:?}"
    );
    let product = service(&platform, config())
        .invite(&user_context(), invitation(vec![Role::ProductAdmin]))
        .await;
    assert!(
        matches!(product, Err(CanonicalError::InvalidArgument { .. })),
        "{product:?}"
    );
    assert!(platform.calls().is_empty());
}

#[test]
fn names_split_at_the_last_space() {
    let split = |name| split_name(name);
    assert_eq!(
        split("Ada King Lovelace"),
        ("Ada King".to_owned(), "Lovelace".to_owned())
    );
    assert_eq!(split("Plato"), ("Plato".to_owned(), "Plato".to_owned()));
}

#[tokio::test]
async fn the_shipped_demo_data_loads_once() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../config/demo-data.json"
    );
    let data: DemoData = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let recorder = Arc::<Recorder>::default();
    let platform: Arc<dyn Platform> = recorder.clone();
    let idp: Arc<dyn SelfSignupIdpV1> = recorder.clone();
    demo::load(&data, &config(), &platform, &idp).await.unwrap();
    let count = |name: &str| recorder.names().iter().filter(|n| *n == name).count();
    let users: usize = data.organizations.iter().map(|o| o.users.len()).sum();
    assert_eq!(count("create_user"), users);
    assert_eq!(count("mark_verified"), users);
    let tenants = count("create_tenant");
    let elections: usize = data.organizations.iter().map(|o| o.elections.len()).sum();
    assert_eq!(count("create_election"), elections);
    demo::load(&data, &config(), &platform, &idp).await.unwrap();
    assert_eq!(
        (
            count("create_user"),
            count("create_tenant"),
            count("create_election")
        ),
        (users, tenants, elections)
    );
}

#[tokio::test]
async fn a_demo_election_that_does_not_open_leaves_no_draft() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../config/demo-data.json"
    );
    let data: DemoData = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let recorder = Arc::new(Recorder {
        fail: Some("open_election"),
        ..Recorder::default()
    });
    let platform: Arc<dyn Platform> = recorder.clone();
    let idp: Arc<dyn SelfSignupIdpV1> = recorder.clone();
    assert!(demo::load(&data, &config(), &platform, &idp).await.is_err());
    let names = recorder.names();
    assert_eq!(names.last().map(String::as_str), Some("delete_election"));
}
