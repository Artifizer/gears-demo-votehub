//! A service on an in-memory SQLite database, with the real voting methods, recorded
//! events and a fake platform: one university with two users who may vote.

use std::collections::BTreeSet;
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use chrono::{DateTime, Duration, SubsecRound, Utc};
use sea_orm_migration::MigratorTrait;
use serde_json::{Value, json};
use toolkit_canonical_errors::CanonicalError;
use toolkit_db::migration_runner::run_migrations_for_testing;
use toolkit_db::outbox::Wake;
use toolkit_db::{ConnectOpts, DBProvider, DbError, DbTx, connect_db};
use toolkit_security::SecurityContext;
use uuid::Uuid;
use vh_elections_sdk::ElectionResourceError;
use vh_elections_sdk::gts::actions;
use vh_elections_sdk::models::{
    Election, ElectionKind, EligibleGroup, NewElection, NewOption, NewQuestion, Quorum, QuorumKind,
    ResultsVisibility, Secrecy,
};
use vh_gear_support::testing::{RecordingPdp, user_context};
use vh_licensing_sdk::models::{License, Limits, PlanId, Usage};
use vh_method_multiple::method::MultipleChoice;
use vh_method_rating::method::Rating;
use vh_method_single::method::SingleChoice;
use vh_methods_sdk::VotingMethodV1;

use super::ElectionService;
use super::ports::{Methods, Notice, Outcome, Platform, Results, StoreError};
use crate::infra::events::EventSink;
use crate::infra::storage::SqlElectionStore;
use crate::infra::storage::migrations::Migrator;

/// Subject of `vh_gear_support::testing::user_context`, an eligible voter.
pub const CALLER: Uuid = Uuid::from_u128(1);
pub const OTHER_VOTER: Uuid = Uuid::from_u128(2);
pub const STUDENTS: Uuid = Uuid::from_u128(0x200);
/// The collection of elections that name none.
pub const GENERAL: Uuid = Uuid::from_u128(0x301);
/// A group of the university nobody is in.
pub const EMPTY: Uuid = Uuid::from_u128(0x201);
pub const COLLECTION: Uuid = Uuid::from_u128(0x300);

/// Notices as recorded: the election and what happened to it.
#[derive(Default)]
pub struct Recorder {
    pub notices: Mutex<Vec<(Uuid, Notice)>>,
    pub down: Mutex<bool>,
}

#[async_trait]
impl EventSink for Recorder {
    async fn record(
        &self,
        _tx: &DbTx<'_>,
        election: &Election,
        notices: &[Notice],
    ) -> Result<Vec<Wake>, StoreError> {
        if *self.down.lock().unwrap() && !notices.is_empty() {
            return Err(StoreError::NotReady);
        }
        let mut all = self.notices.lock().unwrap();
        all.extend(notices.iter().map(|notice| (election.id, *notice)));
        Ok(Vec::new())
    }
}

/// Groups, voters and an account's licence.
pub struct FakePlatform {
    pub limits: Mutex<Limits>,
    pub units: Mutex<BTreeSet<Uuid>>,
    /// (collection, election)
    pub members: Mutex<BTreeSet<(Uuid, Uuid)>>,
    /// What someone else does the next time a unit is taken.
    pub on_take: Mutex<Option<Interruption>>,
    service: Mutex<std::sync::Weak<ElectionService>>,
}

/// A manager's action in the middle of another one.
#[derive(Clone, Copy)]
pub enum Interruption {
    Close(Uuid),
    Delete(Uuid),
}

impl FakePlatform {
    fn licence(&self) -> License {
        License {
            account_id: Uuid::nil(),
            plan: PlanId::TownHall,
            limits: *self.limits.lock().unwrap(),
            overridden: Vec::new(),
            usage: Usage {
                active_elections: u32::try_from(self.units.lock().unwrap().len()).unwrap(),
            },
            changed_at: None,
        }
    }
}

#[async_trait]
impl Platform for FakePlatform {
    async fn has_user_group(&self, _: Uuid, group_id: Uuid) -> Result<bool, CanonicalError> {
        Ok([STUDENTS, EMPTY].contains(&group_id))
    }

    async fn has_collection(&self, _: Uuid, group_id: Uuid) -> Result<bool, CanonicalError> {
        Ok([COLLECTION, GENERAL].contains(&group_id))
    }

    async fn default_collection(&self, _: Uuid) -> Result<Uuid, CanonicalError> {
        Ok(GENERAL)
    }

    async fn join_collection(&self, collection: Uuid, id: Uuid) -> Result<(), CanonicalError> {
        self.members.lock().unwrap().insert((collection, id));
        Ok(())
    }

    async fn leave_collection(&self, collection: Uuid, id: Uuid) -> Result<(), CanonicalError> {
        self.members.lock().unwrap().remove(&(collection, id));
        Ok(())
    }

    async fn eligible_voters(
        &self,
        _: Uuid,
        groups: &[EligibleGroup],
    ) -> Result<BTreeSet<Uuid>, CanonicalError> {
        let students = groups.iter().any(|g| g.group_id == STUDENTS);
        Ok(if students {
            BTreeSet::from([CALLER, OTHER_VOTER])
        } else {
            BTreeSet::new()
        })
    }

    async fn license(&self, _: Uuid) -> Result<License, CanonicalError> {
        Ok(self.licence())
    }

    async fn take_unit(&self, _: Uuid, election_id: Uuid) -> Result<License, CanonicalError> {
        let interruption = self.on_take.lock().unwrap().take();
        let service = self.service.lock().unwrap().upgrade();
        if let (Some(interruption), Some(service)) = (interruption, service) {
            let ctx = user_context();
            match interruption {
                Interruption::Close(id) => {
                    service.transition(&ctx, id, actions::CLOSE).await?;
                }
                Interruption::Delete(id) => service.delete(&ctx, id).await?,
            }
        }
        let limit = self.limits.lock().unwrap().active_elections as usize;
        {
            let mut units = self.units.lock().unwrap();
            if !units.contains(&election_id) && units.len() >= limit {
                return Err(ElectionResourceError::resource_exhausted("limit")
                    .with_quota_violation("active_elections", "limit")
                    .create());
            }
            units.insert(election_id);
        }
        Ok(self.licence())
    }

    async fn return_unit(&self, election_id: Uuid) -> Result<(), CanonicalError> {
        self.units.lock().unwrap().remove(&election_id);
        Ok(())
    }
}

/// Results Engine, with the outcome of every election.
pub struct FakeResults(pub Mutex<Outcome>);

#[async_trait]
impl Results for FakeResults {
    async fn outcome(&self, _: &SecurityContext, _: Uuid) -> Result<Outcome, CanonicalError> {
        Ok(*self.0.lock().unwrap())
    }
}

/// The three plugins, by the instance id each declares.
pub struct Plugins;

impl Plugins {
    fn find(method_type: &str) -> Option<Box<dyn VotingMethodV1>> {
        let all: [Box<dyn VotingMethodV1>; 3] = [
            Box::new(SingleChoice),
            Box::new(MultipleChoice),
            Box::new(Rating),
        ];
        all.into_iter().find(|m| m.method_type() == method_type)
    }
}

impl Methods for Plugins {
    fn known(&self, method_type: &str) -> bool {
        Self::find(method_type).is_some()
    }

    fn check(&self, method_type: &str, config: &Value, options: &[Uuid]) -> Result<(), String> {
        Self::find(method_type)
            .ok_or("unknown")?
            .validate_config(config, options)
            .map_err(|err| err.to_string())
    }
}

/// The service and what stands around it.
pub struct World {
    pub service: Arc<ElectionService>,
    pub store: Arc<SqlElectionStore>,
    pub events: Arc<Recorder>,
    pub platform: Arc<FakePlatform>,
    pub results: Arc<FakeResults>,
    pub db: Arc<DBProvider<DbError>>,
}

impl World {
    pub async fn new() -> Self {
        Self::with(&RecordingPdp::permitting()).await
    }

    pub async fn with(pdp: &Arc<RecordingPdp>) -> Self {
        let dsn = format!(
            "sqlite:file:vh_elections_{}?mode=memory&cache=shared",
            Uuid::new_v4()
        );
        let options = ConnectOpts {
            max_conns: Some(1),
            min_conns: Some(1),
            ..Default::default()
        };
        let db = connect_db(&dsn, options).await.unwrap();
        run_migrations_for_testing(&db, Migrator::migrations())
            .await
            .unwrap();
        let events = Arc::new(Recorder::default());
        let platform = Arc::new(FakePlatform {
            limits: Mutex::new(Limits {
                voters_per_election: 100,
                active_elections: 1,
                secret_ballots: false,
            }),
            units: Mutex::default(),
            members: Mutex::default(),
            on_take: Mutex::default(),
            service: Mutex::default(),
        });
        let db = Arc::new(DBProvider::<DbError>::new(db));
        let store = Arc::new(SqlElectionStore::new(
            Arc::clone(&db),
            Arc::clone(&events) as _,
        ));
        let results = Arc::new(FakeResults(Mutex::new(Outcome::Pending)));
        let service = Arc::new(ElectionService::new(
            pdp.enforcer(),
            Arc::clone(&store) as _,
            Arc::clone(&platform) as _,
            Arc::new(Plugins),
            Arc::clone(&results) as _,
        ));
        Self {
            service,
            store,
            events,
            platform,
            results,
            db,
        }
    }

    /// What happened to `election` so far.
    pub fn notices(&self, election: Uuid) -> Vec<Notice> {
        let all = self.events.notices.lock().unwrap();
        all.iter()
            .filter(|(id, _)| *id == election)
            .map(|(_, notice)| *notice)
            .collect()
    }

    /// Lets the platform act on the service, for [`FakePlatform::on_take`].
    pub fn interrupt(&self) {
        *self.platform.service.lock().unwrap() = Arc::downgrade(&self.service);
    }

    pub fn units(&self) -> usize {
        self.platform.units.lock().unwrap().len()
    }
}

/// Now, as the service rounds it.
pub fn now() -> DateTime<Utc> {
    Utc::now().trunc_subsecs(6)
}

/// A complete election that opens in an hour and closes a day later.
pub fn council() -> NewElection {
    let opens_at = now() + Duration::hours(1);
    NewElection {
        owner_tenant_id: None,
        collection_group_id: None,
        title: " Student council ".to_owned(),
        description: "Choose".to_owned(),
        kind: ElectionKind::Election,
        secrecy: Secrecy::Open,
        opens_at,
        closes_at: opens_at + Duration::days(1),
        quorum: Quorum {
            kind: QuorumKind::Percent,
            value: Some(20),
        },
        results_visibility: ResultsVisibility::AfterRelease,
        eligible_groups: vec![EligibleGroup {
            group_id: STUDENTS,
            include_subgroups: true,
        }],
        questions: vec![NewQuestion {
            title: "Who?".to_owned(),
            description: String::new(),
            method_type: SingleChoice.method_type().to_owned(),
            method_config: json!({}),
            required: true,
            options: ["Ada", "Grace"]
                .map(|label| NewOption {
                    label: label.to_owned(),
                })
                .to_vec(),
        }],
    }
}
