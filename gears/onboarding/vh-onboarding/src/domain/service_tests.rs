//! The sign-up saga and its compensation, invitations, and the switches around them.

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use serde_json::Value;
use toolkit_canonical_errors::CanonicalError;
use toolkit_security::SecurityContext;
use uuid::Uuid;
use vh_access_sdk::models::{NewRoleAssignment, Role};
use vh_ballot_box_sdk::models::{BallotForm, FormOption, FormQuestion, NewBallot, Participation};
use vh_elections_sdk::models::{ElectionStatus, NewElection};
use vh_gear_support::testing::{RecordingPdp, user_context};
use vh_licensing_sdk::models::PlanId;
use vh_onboarding_sdk::models::{
    GithubInvitationStatus, GithubInvitee, GithubMemberStatus, NewGithubImport,
    NewGithubInvitations, NewInvitation, NewSignup, SignedInIdentity, SignupStatus, SocialSignup,
};
use vh_onboarding_sdk::{GithubIdentity, SelfSignupIdpV1, SignupResourceError};

use super::{SignupService, split_name};
use crate::config::OnboardingConfig;
use crate::demo_data::{DemoData, DemoStage};
use crate::domain::demo;
use crate::domain::github::{
    GithubDirectory, GithubImports, GithubPeople, GithubPerson, GithubSource,
};
use crate::domain::platform::{NewGroup, NewTenant, NewUser, Platform};

const ROOT: Uuid = Uuid::from_u128(1);
const SERVICE: Uuid = Uuid::from_u128(2);
const NEW_USER: Uuid = Uuid::from_u128(3);

/// An election of the [`Recorder`]: its questions and options have their positions as ids.
struct FakeElection {
    definition: NewElection,
    status: ElectionStatus,
    voted: Vec<Uuid>,
}

impl FakeElection {
    fn form(&self, id: Uuid, voter: Uuid) -> BallotForm {
        let position = |n: usize| Uuid::from_u128(u128::try_from(n).unwrap());
        let today = self.definition.opens_at.date_naive();
        BallotForm {
            election_id: id,
            title: self.definition.title.clone(),
            description: String::new(),
            owner_tenant_id: ROOT,
            status: self.status,
            kind: vh_elections_sdk::models::ElectionKind::Election,
            secret: false,
            results_visibility: self.definition.results_visibility,
            opens_at: self.definition.opens_at,
            closes_at: self.definition.closes_at,
            voter_limit_reached: false,
            participation: self.voted.contains(&voter).then(|| Participation {
                election_id: id,
                receipt: String::new(),
                cast_on: today,
                cast_at: None,
            }),
            own_choices: None,
            questions: self
                .definition
                .questions
                .iter()
                .enumerate()
                .map(|(n, q)| FormQuestion {
                    id: position(n),
                    title: q.title.clone(),
                    description: q.description.clone(),
                    method_type: q.method_type.clone(),
                    method_config: q.method_config.clone(),
                    ballot_schema: Value::Null,
                    required: q.required,
                    options: (0..q.options.len())
                        .map(|o| FormOption {
                            id: position(o),
                            label: q.options[o].label.clone(),
                        })
                        .collect(),
                })
                .collect(),
        }
    }
}

/// What the voting methods ask of a choice.
fn assert_fits(question: &FormQuestion, value: &Value) {
    let is_option = |id: &str| question.options.iter().any(|o| o.id.to_string() == id);
    let limit = |name: &str| question.method_config[name].as_u64().unwrap();
    if let Some(option) = value.get("option_id") {
        assert!(is_option(option.as_str().unwrap()));
    } else if let Some(chosen) = value.get("option_ids") {
        let mut ids: Vec<&str> = chosen
            .as_array()
            .unwrap()
            .iter()
            .map(|id| id.as_str().unwrap())
            .collect();
        assert!(ids.iter().all(|id| is_option(id)));
        let count = ids.len();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), count, "an option is chosen once");
        let count = u64::try_from(count).unwrap();
        assert!((limit("min_choices")..=limit("max_choices")).contains(&count));
    } else {
        let ratings = value["ratings"].as_object().unwrap();
        assert_eq!(ratings.len(), question.options.len());
        assert!(ratings.keys().all(|id| is_option(id)));
        let scale = limit("scale_min")..=limit("scale_max");
        assert!(
            ratings
                .values()
                .all(|s| scale.contains(&s.as_u64().unwrap()))
        );
    }
}

/// Records every call; fails the one named in `fail`.
#[derive(Default)]
struct Recorder {
    calls: Mutex<Vec<String>>,
    users: Mutex<HashMap<String, Uuid>>,
    elections: Mutex<HashMap<Uuid, FakeElection>>,
    /// The first release finds the ballots uncounted.
    uncounted: AtomicBool,
    nobody_eligible: bool,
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

    fn set_status(&self, id: Uuid, status: ElectionStatus) {
        self.elections.lock().unwrap().get_mut(&id).unwrap().status = status;
    }

    fn count(&self, name: &str) -> usize {
        self.names().iter().filter(|n| *n == name).count()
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
        let mut users = self.users.lock().unwrap();
        // The test of the rate limit signs the same address up again.
        if user.password.is_none() && users.contains_key(&user.username) {
            return Err(SignupResourceError::already_exists("the user exists")
                .with_resource(user.username)
                .create());
        }
        // The first is the one the sign-up tests look for.
        let id = if users.is_empty() {
            NEW_USER
        } else {
            Uuid::new_v4()
        };
        users.insert(user.username, id);
        Ok(id)
    }
    async fn find_user(
        &self,
        _: &SecurityContext,
        _: Uuid,
        username: &str,
    ) -> Result<Option<Uuid>, CanonicalError> {
        Ok(self.users.lock().unwrap().get(username).copied())
    }
    async fn user_addresses(
        &self,
        _: &SecurityContext,
        _: Uuid,
    ) -> Result<HashSet<String>, CanonicalError> {
        Ok(self.users.lock().unwrap().keys().cloned().collect())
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
    async fn find_election(
        &self,
        _: &SecurityContext,
        _: Uuid,
        title: &str,
    ) -> Result<Option<(Uuid, ElectionStatus)>, CanonicalError> {
        let elections = self.elections.lock().unwrap();
        let found = elections.iter().find(|(_, e)| e.definition.title == title);
        Ok(found.map(|(id, e)| (*id, e.status)))
    }
    async fn create_election(
        &self,
        _: &SecurityContext,
        e: NewElection,
    ) -> Result<Uuid, CanonicalError> {
        self.note("create_election", &e.title)?;
        let id = Uuid::new_v4();
        let election = FakeElection {
            definition: e,
            status: ElectionStatus::Draft,
            voted: Vec::new(),
        };
        self.elections.lock().unwrap().insert(id, election);
        Ok(id)
    }
    async fn schedule_election(&self, _: &SecurityContext, id: Uuid) -> Result<(), CanonicalError> {
        self.note("schedule_election", "")?;
        self.set_status(id, ElectionStatus::Scheduled);
        Ok(())
    }
    async fn open_election(&self, _: &SecurityContext, id: Uuid) -> Result<(), CanonicalError> {
        self.note("open_election", "")?;
        self.set_status(id, ElectionStatus::Open);
        Ok(())
    }
    async fn close_election(&self, ctx: &SecurityContext, id: Uuid) -> Result<(), CanonicalError> {
        assert_ne!(ctx.subject_id(), SERVICE, "a manager closes");
        self.note("close_election", "")?;
        self.set_status(id, ElectionStatus::Closed);
        Ok(())
    }
    async fn release_election(
        &self,
        ctx: &SecurityContext,
        id: Uuid,
    ) -> Result<(), CanonicalError> {
        assert_ne!(ctx.subject_id(), SERVICE, "a manager releases");
        self.note("release_election", "")?;
        if self.uncounted.fetch_and(false, Ordering::SeqCst) {
            return Err(SignupResourceError::failed_precondition()
                .with_precondition_violation("results", "still counting", "NOT_RECONCILED")
                .create());
        }
        self.set_status(id, ElectionStatus::Released);
        Ok(())
    }
    async fn ballot_form(
        &self,
        ctx: &SecurityContext,
        id: Uuid,
    ) -> Result<BallotForm, CanonicalError> {
        if self.nobody_eligible {
            return Err(SignupResourceError::permission_denied()
                .with_reason("NOT_ELIGIBLE")
                .create());
        }
        Ok(self.elections.lock().unwrap()[&id].form(id, ctx.subject_id()))
    }
    async fn cast_ballot(
        &self,
        ctx: &SecurityContext,
        id: Uuid,
        ballot: NewBallot,
    ) -> Result<(), CanonicalError> {
        self.note("cast_ballot", "")?;
        let mut elections = self.elections.lock().unwrap();
        let election = elections.get_mut(&id).unwrap();
        assert_eq!(election.status, ElectionStatus::Open);
        let voter = ctx.subject_id();
        assert!(!election.voted.contains(&voter), "a voter votes once");
        for question in election.form(id, voter).questions {
            let choice = ballot.choices.iter().find(|c| c.question_id == question.id);
            match choice {
                Some(choice) => assert_fits(&question, &choice.value),
                None => assert!(!question.required, "{}", question.title),
            }
        }
        election.voted.push(voter);
        Ok(())
    }
    async fn delete_election(&self, _: &SecurityContext, id: Uuid) -> Result<(), CanonicalError> {
        self.elections.lock().unwrap().remove(&id);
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
    async fn tenants_of(
        &self,
        people: &[GithubIdentity],
    ) -> Result<Vec<Option<Uuid>>, CanonicalError> {
        Ok(people
            .iter()
            .map(|person| (person.login == "faculty").then_some(ROOT))
            .collect())
    }
    async fn link_github(&self, _: Uuid, who: &GithubIdentity) -> Result<(), CanonicalError> {
        self.note("link_github", &format!("{} {}", who.id, who.login))
    }
    async fn mark_verified(&self, _: Uuid) -> Result<(), CanonicalError> {
        self.note("mark_verified", "")
    }
}

#[async_trait]
impl GithubDirectory for Recorder {
    async fn members(&self, from: &GithubSource, _: &str) -> Result<GithubPeople, CanonicalError> {
        self.note("members", &format!("{}/{:?}", from.organization, from.team))?;
        let person = |id, login: &str, email: Option<&str>, email_verified| GithubPerson {
            identity: GithubIdentity {
                id,
                login: login.to_owned(),
                email: email.map(str::to_owned),
            },
            email_verified,
            name: (id == 1).then(|| "Ada King Lovelace".to_owned()),
        };
        Ok(GithubPeople {
            people: vec![
                person(4, "faculty", None, false),
                person(3, "Cleo", None, false),
                person(2, "bob", Some("bob@home.example"), false),
                person(1, "ada", Some("ada@acme.example"), true),
            ],
            truncated: false,
        })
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
    assert_eq!(off.social_providers, ["github"], "for the users who exist");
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

fn shipped(file: &str) -> DemoData {
    let path = format!("{}/../../../config/{file}", env!("CARGO_MANIFEST_DIR"));
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

async fn load(data: &DemoData, recorder: &Arc<Recorder>) -> anyhow::Result<()> {
    let platform: Arc<dyn Platform> = recorder.clone();
    let idp: Arc<dyn SelfSignupIdpV1> = recorder.clone();
    demo::load(data, &config(), &platform, &idp).await
}

#[tokio::test]
async fn the_shipped_demo_data_loads_once() {
    for file in ["demo-data.json", "demo-world.json"] {
        let data = shipped(file);
        let recorder = Arc::<Recorder>::default();
        load(&data, &recorder).await.unwrap();
        let users: usize = data.organizations.iter().map(|o| o.users.len()).sum();
        assert_eq!(recorder.count("create_user"), users);
        assert_eq!(recorder.count("mark_verified"), users);
        let elections: Vec<_> = data
            .organizations
            .iter()
            .flat_map(|o| &o.elections)
            .collect();
        assert_eq!(recorder.count("create_election"), elections.len());
        let ballots: usize = elections.iter().map(|e| e.ballots.len()).sum();
        assert_eq!(recorder.count("cast_ballot"), ballots);
        let before = recorder.calls().len();
        load(&data, &recorder).await.unwrap();
        assert_eq!(recorder.calls().len(), before + repeated(&data), "{file}");
    }
}

/// Role assignments of groups are the only calls that are made again.
fn repeated(data: &DemoData) -> usize {
    let groups = data.organizations.iter().flat_map(|o| &o.groups);
    groups.map(|group| group.roles.len()).sum()
}

#[tokio::test]
async fn demo_elections_reach_their_stage() {
    let data = shipped("demo-world.json");
    let recorder = Arc::new(Recorder {
        uncounted: AtomicBool::new(true),
        ..Recorder::default()
    });
    load(&data, &recorder).await.unwrap();
    let elections = recorder.elections.lock().unwrap();
    for wanted in data.organizations.iter().flat_map(|o| &o.elections) {
        let made = elections
            .values()
            .find(|e| e.definition.title == wanted.title)
            .unwrap();
        let status = match wanted.stage {
            DemoStage::Draft => ElectionStatus::Draft,
            DemoStage::Scheduled => ElectionStatus::Scheduled,
            DemoStage::Open => ElectionStatus::Open,
            DemoStage::Closed => ElectionStatus::Closed,
            DemoStage::Released => ElectionStatus::Released,
        };
        assert_eq!(
            (made.status, made.voted.len()),
            (status, wanted.ballots.len()),
            "{}",
            wanted.title
        );
    }
}

#[tokio::test]
async fn only_the_demo_users_get_a_password() {
    let data = shipped("demo-world.json");
    let recorder = Arc::<Recorder>::default();
    load(&data, &recorder).await.unwrap();
    let with_password = recorder
        .calls()
        .iter()
        .filter(|call| call.starts_with("create_user") && call.contains("<redacted>"))
        .count();
    let small = shipped("demo-data.json");
    let demo_users: usize = small.organizations.iter().map(|o| o.users.len()).sum();
    assert_eq!(with_password, demo_users);
}

#[tokio::test]
async fn an_election_that_opened_without_the_demo_voters_is_left_alone() {
    let mut data = shipped("demo-world.json");
    for organization in &mut data.organizations {
        organization
            .elections
            .retain(|e| e.stage == DemoStage::Open);
    }
    let recorder = Arc::new(Recorder {
        nobody_eligible: true,
        ..Recorder::default()
    });
    load(&data, &recorder).await.unwrap();
    assert_eq!(recorder.count("cast_ballot"), 0);
}

#[tokio::test]
async fn a_demo_election_that_does_not_open_leaves_no_draft() {
    let recorder = Arc::new(Recorder {
        fail: Some("open_election"),
        ..Recorder::default()
    });
    assert!(load(&shipped("demo-data.json"), &recorder).await.is_err());
    let names = recorder.names();
    assert_eq!(names.last().map(String::as_str), Some("delete_election"));
}

fn imports(platform: &Arc<Recorder>, pdp: &Arc<RecordingPdp>, sign_in: bool) -> GithubImports {
    let service = SignupService::new(config(), pdp.enforcer(), platform.clone(), platform.clone());
    GithubImports::new(
        Arc::new(service),
        platform.clone(),
        platform.clone(),
        platform.clone(),
        sign_in,
    )
}

fn acme(organization: &str, team: &str, token: &str) -> NewGithubImport {
    NewGithubImport {
        tenant_id: ROOT,
        organization: organization.to_owned(),
        team: Some(team.to_owned()),
        token: token.to_owned(),
    }
}

fn invitee(login: &str, email: &str) -> GithubInvitee {
    GithubInvitee {
        login: login.to_owned(),
        email: email.to_owned(),
        first_name: "Some".to_owned(),
        last_name: "One".to_owned(),
    }
}

#[tokio::test]
async fn an_import_tells_the_uninvited_from_the_members() {
    let platform = Arc::<Recorder>::default();
    let known = ("bob@home.example".to_owned(), Uuid::from_u128(9));
    platform.users.lock().unwrap().insert(known.0, known.1);
    let imports = imports(&platform, &RecordingPdp::permitting(), true);
    let list = imports
        .create(&user_context(), acme(" acme ", " ", "t0ken"))
        .await
        .unwrap();
    assert_eq!(platform.calls(), ["members acme/None"]);
    let seen: Vec<_> = list
        .members
        .iter()
        .map(|m| (m.login.as_str(), m.first_name.as_str(), m.status))
        .collect();
    assert_eq!(
        seen,
        [
            ("ada", "Ada King", GithubMemberStatus::Uninvited),
            ("bob", "bob", GithubMemberStatus::Member),
            ("Cleo", "Cleo", GithubMemberStatus::Uninvited),
            ("faculty", "faculty", GithubMemberStatus::Member),
        ]
    );
}

#[tokio::test]
async fn invitees_are_invited_and_connected_only_at_the_email_github_shows() {
    let platform = Arc::<Recorder>::default();
    let imports = imports(&platform, &RecordingPdp::permitting(), true);
    let ctx = user_context();
    let list = imports
        .create(&ctx, acme("acme", "core", "t"))
        .await
        .unwrap();
    let people = vec![
        invitee("ADA", "Ada@Acme.example"),
        invitee("bob", "someone.else@home.example"),
        invitee("cleo", "ada@acme.example"),
        invitee("mallory", "mallory@home.example"),
    ];
    let roles = vec![Role::Voter];
    let made = imports
        .invite(&ctx, list.id, NewGithubInvitations { people, roles })
        .await
        .unwrap();
    let outcomes: Vec<_> = made
        .results
        .iter()
        .map(|r| (r.status, r.github_linked))
        .collect();
    assert_eq!(
        outcomes,
        [
            (GithubInvitationStatus::Invited, true),
            (GithubInvitationStatus::Invited, false),
            (GithubInvitationStatus::AlreadyRegistered, false),
            (GithubInvitationStatus::Failed, false),
        ]
    );
    let calls = platform.calls();
    assert!(calls.contains(&"link_github 1 ada".to_owned()), "{calls:?}");
    assert_eq!(platform.count("link_github"), 1);
    assert_eq!(platform.count("mark_verified"), 1);
    assert_eq!(platform.count("password_email"), 2);
}

#[tokio::test]
async fn an_invitation_stands_without_the_github_account() {
    for (fail, sign_in, links) in [(Some("link_github"), true, 1), (None, false, 0)] {
        let platform = Arc::new(Recorder {
            fail,
            ..Recorder::default()
        });
        let imports = imports(&platform, &RecordingPdp::permitting(), sign_in);
        let ctx = user_context();
        let list = imports.create(&ctx, acme("acme", "", "t")).await.unwrap();
        let invitations = NewGithubInvitations {
            people: vec![invitee("ada", "ada@acme.example")],
            roles: vec![],
        };
        let made = imports.invite(&ctx, list.id, invitations).await.unwrap();
        assert_eq!(made.results[0].status, GithubInvitationStatus::Invited);
        assert!(!made.results[0].github_linked);
        assert_eq!(platform.count("link_github"), links);
        assert_eq!(platform.count("delete_user"), 0);
    }
}

#[tokio::test]
async fn an_import_is_refused_before_github_is_asked() {
    let platform = Arc::<Recorder>::default();
    let denied = imports(&platform, &RecordingPdp::denying(), true)
        .create(&user_context(), acme("acme", "", "t"))
        .await;
    assert!(matches!(
        denied,
        Err(CanonicalError::PermissionDenied { .. })
    ));
    let imports = imports(&platform, &RecordingPdp::permitting(), true);
    for bad in [
        acme("acme/core", "", "t"),
        acme("acme", "core team", "t"),
        acme("acme", "", " "),
        acme("acme", "", "a\nb"),
    ] {
        let result = imports.create(&user_context(), bad).await;
        assert!(matches!(
            result,
            Err(CanonicalError::InvalidArgument { .. })
        ));
    }
    assert!(platform.calls().is_empty());
}

#[tokio::test]
async fn an_import_belongs_to_who_made_it_and_gives_no_product_role() {
    let platform = Arc::<Recorder>::default();
    let imports = imports(&platform, &RecordingPdp::permitting(), true);
    let ctx = user_context();
    let list = imports.create(&ctx, acme("acme", "", "t")).await.unwrap();
    let asking = |roles| NewGithubInvitations {
        people: vec![invitee("ada", "ada@acme.example")],
        roles,
    };
    let stranger = SecurityContext::builder()
        .subject_id(SERVICE)
        .subject_tenant_id(ROOT)
        .build()
        .unwrap();
    for (ctx, id) in [(&stranger, list.id), (&ctx, Uuid::new_v4())] {
        let result = imports.invite(ctx, id, asking(vec![])).await;
        assert!(matches!(result, Err(CanonicalError::NotFound { .. })));
    }
    let product = imports
        .invite(&ctx, list.id, asking(vec![Role::ProductAdmin]))
        .await;
    assert!(matches!(
        product,
        Err(CanonicalError::InvalidArgument { .. })
    ));
    assert_eq!(platform.count("create_user"), 0);
}
