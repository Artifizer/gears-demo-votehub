//! An engine and a service on an in-memory SQLite database, with the real voting methods,
//! recorded events, and an Election Manager and a Ballot Box that hold one election.

use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use authz_resolver_sdk::{
    AuthZResolverApi, EvaluationBatchRequest, EvaluationBatchResponse, EvaluationRequest,
    EvaluationResponse, EvaluationResponseContext, PolicyEnforcer,
};
use chrono::{DateTime, TimeDelta, TimeZone, Utc};
use sea_orm_migration::MigratorTrait;
use serde_json::{Value, json};
use toolkit_canonical_errors::CanonicalError;
use toolkit_db::migration_runner::run_migrations_for_testing;
use toolkit_db::outbox::Wake;
use toolkit_db::{ConnectOpts, DBProvider, Db, DbError, DbTx, connect_db};
use toolkit_security::{AccessScope, PlatformSecurityContext, SecurityContext};
use uuid::Uuid;
use vh_ballot_box_sdk::models::{BallotCounts, Choice};
use vh_elections_sdk::ElectionResourceError;
use vh_elections_sdk::models::{
    Election, ElectionKind, ElectionOption, ElectionStatus, Question, Quorum, QuorumKind,
    ResultsVisibility, Secrecy,
};
use vh_method_multiple::method::MultipleChoice;
use vh_method_rating::method::Rating;
use vh_method_single::method::SingleChoice;
use vh_methods_sdk::VotingMethodV1;
use vh_results_sdk::gts::actions;

use super::engine::{Fact, Happened, Timing};
use super::ports::{
    Ballots, Elections, Figures, Methods, Notice, ResultsStore, StoreError, Visible,
};
use super::{Engine, ResultsService};
use crate::infra::events::EventSink;
use crate::infra::storage::SqlResultsStore;
use crate::infra::storage::migrations::Migrator;

pub const ELECTION: Uuid = Uuid::from_u128(0xe1);
/// Tenant of the election, which is also the home of [`user`].
pub const TENANT: Uuid = Uuid::from_u128(0x6e6f_7274_6862_4000_8000_0000_0000_0001);
pub const CHAIR: Uuid = Uuid::from_u128(0x10);
pub const FOOD: Uuid = Uuid::from_u128(0x20);
pub const ADA: Uuid = Uuid::from_u128(0x11);
pub const GRACE: Uuid = Uuid::from_u128(0x12);
pub const SOUP: Uuid = Uuid::from_u128(0x21);

/// Noon of the day of the election.
pub fn noon() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 5, 4, 12, 0, 0).unwrap()
}

pub fn seconds(count: i64) -> TimeDelta {
    TimeDelta::seconds(count)
}

/// The user number `n` of the university.
pub fn user(n: u128) -> SecurityContext {
    SecurityContext::builder()
        .subject_id(Uuid::from_u128(n))
        .subject_tenant_id(TENANT)
        .build()
        .unwrap()
}

/// Published notices, each with the figures it was published with.
#[derive(Default)]
pub struct Published(pub Mutex<Vec<(Notice, Figures)>>);

impl Published {
    pub fn take(&self) -> Vec<Notice> {
        let all = std::mem::take(&mut *self.0.lock().unwrap());
        all.into_iter().map(|(notice, _)| notice).collect()
    }
}

#[async_trait]
impl EventSink for Published {
    async fn record(
        &self,
        _tx: &DbTx<'_>,
        figures: &Figures,
        notices: &[Notice],
    ) -> Result<Vec<Wake>, StoreError> {
        let mut all = self.0.lock().unwrap();
        all.extend(notices.iter().map(|notice| (*notice, figures.clone())));
        Ok(Vec::new())
    }
}

/// Election Manager with one election.
pub struct FakeElections {
    pub election: Mutex<Election>,
    pub voters: Mutex<Vec<Uuid>>,
    /// Whether callers may see the election.
    pub visible: Mutex<bool>,
}

#[async_trait]
impl Elections for FakeElections {
    async fn get(&self, id: Uuid) -> Result<Option<Election>, CanonicalError> {
        let election = self.election.lock().unwrap().clone();
        Ok((election.id == id).then_some(election))
    }

    async fn active(&self) -> Result<Vec<(Uuid, ElectionStatus)>, CanonicalError> {
        let election = self.election.lock().unwrap();
        let active = [ElectionStatus::Open, ElectionStatus::Closed];
        Ok(active
            .contains(&election.status)
            .then_some((election.id, election.status))
            .into_iter()
            .collect())
    }

    async fn voters(&self, _: Uuid, after: Option<Uuid>) -> Result<Vec<Uuid>, CanonicalError> {
        let voters = self.voters.lock().unwrap();
        let next = voters.iter().filter(|voter| Some(**voter) > after);
        Ok(next.take(2).copied().collect())
    }

    async fn visible(&self, _: &SecurityContext, _: Uuid) -> Result<Visible, CanonicalError> {
        if !*self.visible.lock().unwrap() {
            return Err(ElectionResourceError::permission_denied()
                .with_reason("NOT_ELIGIBLE")
                .create());
        }
        let election = self.election.lock().unwrap();
        Ok(Visible {
            status: election.status,
            visibility: election.results_visibility,
            secrecy: election.secrecy,
        })
    }

    async fn scheduled(&self, _: &SecurityContext) -> Result<u64, CanonicalError> {
        Ok(4)
    }
}

/// Ballot Box.
#[derive(Default)]
pub struct FakeBallots {
    pub stored: Mutex<Vec<Vec<Choice>>>,
    /// Participations without a ballot.
    pub lost: Mutex<u64>,
}

#[async_trait]
impl Ballots for FakeBallots {
    async fn counts(&self, election_id: Uuid) -> Result<BallotCounts, CanonicalError> {
        let ballots = self.stored.lock().unwrap().len() as u64;
        Ok(BallotCounts {
            election_id,
            participations: ballots + *self.lost.lock().unwrap(),
            sealed_ballots: ballots,
        })
    }

    async fn page(
        &self,
        _: Uuid,
        cursor: Option<String>,
    ) -> Result<(Vec<Vec<Choice>>, Option<String>), CanonicalError> {
        let from: usize = cursor.map_or(0, |cursor| cursor.parse().unwrap());
        let stored = self.stored.lock().unwrap();
        let page: Vec<_> = stored.iter().skip(from).take(2).cloned().collect();
        let next = from + page.len();
        Ok((page, (next < stored.len()).then(|| next.to_string())))
    }
}

/// The three plugins, by the instance id each declares.
pub struct Plugins;

impl Plugins {
    fn find(method_type: &str) -> Result<Box<dyn VotingMethodV1>, String> {
        let all: [Box<dyn VotingMethodV1>; 3] = [
            Box::new(SingleChoice),
            Box::new(MultipleChoice),
            Box::new(Rating),
        ];
        all.into_iter()
            .find(|method| method.method_type() == method_type)
            .ok_or_else(|| "no plugin".to_owned())
    }
}

impl Methods for Plugins {
    fn count(
        &self,
        method_type: &str,
        config: &Value,
        options: &[Uuid],
        choices: &[Value],
    ) -> Result<Value, String> {
        Self::find(method_type)?
            .count(config, options, choices)
            .map_err(|err| err.to_string())
    }

    fn merge(&self, method_type: &str, left: &Value, right: &Value) -> Result<Value, String> {
        Self::find(method_type)?
            .merge(left, right)
            .map_err(|err| err.to_string())
    }
}

/// A PDP that permits everything but the actions of staff.
struct VoterPdp;

#[async_trait]
impl AuthZResolverApi for VoterPdp {
    async fn evaluate(
        &self,
        _: PlatformSecurityContext,
        request: EvaluationRequest,
    ) -> Result<EvaluationResponse, CanonicalError> {
        Ok(EvaluationResponse {
            decision: request.action.name != actions::GET_UNRELEASED,
            context: EvaluationResponseContext::default(),
        })
    }

    async fn evaluate_batch(
        &self,
        _: PlatformSecurityContext,
        _: EvaluationBatchRequest,
    ) -> Result<EvaluationBatchResponse, CanonicalError> {
        Err(CanonicalError::internal("not used").create())
    }
}

/// Permits voters what the roles of a voter permit.
pub fn voter_enforcer() -> PolicyEnforcer {
    PolicyEnforcer::new(Arc::new(VoterPdp))
}

/// The engine and what stands around it.
pub struct World {
    pub engine: Engine,
    pub store: SqlResultsStore,
    pub events: Arc<Published>,
    pub elections: Arc<FakeElections>,
    pub ballots: Arc<FakeBallots>,
    pub db: Arc<DBProvider<DbError>>,
}

pub async fn database() -> Db {
    let dsn = format!(
        "sqlite:file:vh_results_{}?mode=memory&cache=shared",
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
    db
}

impl World {
    pub async fn new(secrecy: Secrecy) -> Self {
        let events = Arc::new(Published::default());
        let db = Arc::new(DBProvider::<DbError>::new(database().await));
        let store = SqlResultsStore::new(Arc::clone(&db), Arc::clone(&events) as _);
        let elections = Arc::new(FakeElections {
            election: Mutex::new(election(secrecy)),
            voters: Mutex::new((1..=5).map(Uuid::from_u128).collect()),
            visible: Mutex::new(true),
        });
        let ballots = Arc::new(FakeBallots::default());
        let engine = Engine::new(
            Arc::new(store.clone()),
            Arc::clone(&elections) as _,
            Arc::clone(&ballots) as _,
            Arc::new(Plugins),
            Timing::default(),
        );
        Self {
            engine,
            store,
            events,
            elections,
            ballots,
            db,
        }
    }

    pub fn service(&self, enforcer: PolicyEnforcer) -> ResultsService {
        ResultsService::new(
            enforcer,
            Arc::new(self.store.clone()),
            Arc::clone(&self.elections) as _,
            3,
        )
    }

    pub fn change(&self, change: impl FnOnce(&mut Election)) {
        change(&mut self.elections.election.lock().unwrap());
    }

    /// Stores a ballot at Ballot Box and returns its event.
    pub fn cast(&self, chair: Uuid, rating: i64, at: DateTime<Utc>) -> Happened {
        let choices = ballot(chair, rating);
        self.ballots.stored.lock().unwrap().push(choices.clone());
        let secret = self.elections.election.lock().unwrap().secrecy == Secrecy::Secret;
        happened(
            Fact::Accepted(if secret { Vec::new() } else { choices }),
            at,
        )
    }

    pub async fn apply(&self, event: &Happened) {
        assert!(self.engine.apply(&self.store, event).await.unwrap());
    }

    /// Ends voting at Election Manager and tells the engine.
    pub async fn close(&self, at: DateTime<Utc>) {
        self.change(|election| election.status = ElectionStatus::Closed);
        self.apply(&happened(Fact::Closed, at)).await;
    }

    /// Releases at Election Manager and tells the engine.
    pub async fn release(&self, at: DateTime<Utc>) {
        self.change(|election| {
            election.status = ElectionStatus::Released;
            election.released_at = Some(at);
        });
        self.apply(&happened(Fact::Released, at)).await;
    }

    pub async fn figures(&self) -> Figures {
        self.store
            .find(&AccessScope::allow_all(), ELECTION)
            .await
            .unwrap()
            .unwrap()
    }
}

/// A new event about the election.
pub fn happened(fact: Fact, at: DateTime<Utc>) -> Happened {
    Happened {
        event_id: Uuid::new_v4(),
        election_id: ELECTION,
        at,
        fact,
    }
}

/// Votes for Ada and Grace in the first question.
pub fn chair_counts(outcome: &Value) -> [u64; 2] {
    [ADA, GRACE].map(|option| outcome["counts"][option.to_string()].as_u64().unwrap())
}

/// An open election with a single choice and a rating, and five voters.
pub fn election(secrecy: Secrecy) -> Election {
    let now = noon();
    let option = |id, label: &str| ElectionOption {
        id,
        position: 0,
        label: label.to_owned(),
    };
    Election {
        id: ELECTION,
        owner_tenant_id: TENANT,
        collection_group_id: None,
        title: "Council".to_owned(),
        description: "Choose".to_owned(),
        kind: ElectionKind::Election,
        status: ElectionStatus::Open,
        secrecy,
        opens_at: now - TimeDelta::hours(1),
        closes_at: now + TimeDelta::hours(1),
        quorum: Quorum {
            kind: QuorumKind::Percent,
            value: Some(50),
        },
        results_visibility: ResultsVisibility::AfterRelease,
        voter_limit: Some(100),
        eligible_count: Some(5),
        eligible_groups: Vec::new(),
        questions: vec![
            Question {
                id: CHAIR,
                position: 0,
                title: "Chair?".to_owned(),
                description: String::new(),
                method_type: SingleChoice.method_type().to_owned(),
                method_config: json!({}),
                required: true,
                options: vec![option(ADA, "Ada"), option(GRACE, "Grace")],
            },
            Question {
                id: FOOD,
                position: 1,
                title: "Food?".to_owned(),
                description: String::new(),
                method_type: Rating.method_type().to_owned(),
                method_config: json!({"scale_min": 1, "scale_max": 5}),
                required: true,
                options: vec![option(SOUP, "Soup")],
            },
        ],
        created_at: now,
        updated_at: now,
        released_at: None,
        released_by: None,
    }
}

fn ballot(chair: Uuid, rating: i64) -> Vec<Choice> {
    vec![
        Choice {
            question_id: CHAIR,
            value: json!({"option_id": chair}),
        },
        Choice {
            question_id: FOOD,
            value: json!({"ratings": {SOUP.to_string(): rating}}),
        },
    ]
}
