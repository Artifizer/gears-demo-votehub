//! A service on an in-memory SQLite database, with the real voting methods, recorded
//! events and an Election Manager that knows one election.

use std::collections::BTreeSet;
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use chrono::{Duration, Utc};
use sea_orm_migration::MigratorTrait;
use serde_json::{Value, json};
use toolkit_canonical_errors::CanonicalError;
use toolkit_db::migration_runner::run_migrations_for_testing;
use toolkit_db::outbox::Wake;
use toolkit_db::{ConnectOpts, DBProvider, Db, DbError, DbTx, connect_db};
use toolkit_security::SecurityContext;
use uuid::Uuid;
use vh_ballot_box_sdk::models::{Choice, NewBallot};
use vh_elections_sdk::ElectionResourceError;
use vh_elections_sdk::models::{
    Election, ElectionKind, ElectionOption, ElectionStatus, Question, Quorum, QuorumKind,
    ResultsVisibility, Secrecy, VotingView,
};
use vh_gear_support::testing::RecordingPdp;
use vh_method_multiple::method::MultipleChoice;
use vh_method_rating::method::Rating;
use vh_method_single::method::SingleChoice;
use vh_methods_sdk::VotingMethodV1;

use super::BallotService;
use super::ports::{Ballot, Elections, Methods, StoreError};
use crate::infra::events::EventSink;
use crate::infra::storage::migrations::Migrator;
use crate::infra::storage::{BallotSeal, SqlBallotStore};

pub const ELECTION: Uuid = Uuid::from_u128(0xe1);
/// Tenant of the election, which is also the home of [`voter`].
pub const TENANT: Uuid = Uuid::from_u128(0x6e6f_7274_6862_4000_8000_0000_0000_0001);
pub const CHAIR: Uuid = Uuid::from_u128(0x10);
pub const FOOD: Uuid = Uuid::from_u128(0x20);
pub const ADA: Uuid = Uuid::from_u128(0x11);
pub const GRACE: Uuid = Uuid::from_u128(0x12);
pub const SOUP: Uuid = Uuid::from_u128(0x21);

/// The user number `n` of the university.
pub fn voter(n: u128) -> SecurityContext {
    SecurityContext::builder()
        .subject_id(Uuid::from_u128(n))
        .subject_tenant_id(TENANT)
        .build()
        .unwrap()
}

/// Ballots as announced.
#[derive(Default)]
pub struct Recorder {
    pub ballots: Mutex<Vec<Ballot>>,
    pub down: Mutex<bool>,
}

#[async_trait]
impl EventSink for Recorder {
    async fn accepted(&self, _tx: &DbTx<'_>, ballot: &Ballot) -> Result<Vec<Wake>, StoreError> {
        if *self.down.lock().unwrap() {
            return Err(StoreError::NotReady);
        }
        self.ballots.lock().unwrap().push(ballot.clone());
        Ok(Vec::new())
    }
}

/// Election Manager with one election; users 1 to 99 are in its snapshot.
pub struct FakeElections(pub Mutex<Election>);

#[async_trait]
impl Elections for FakeElections {
    async fn for_voting(
        &self,
        ctx: &SecurityContext,
        election_id: Uuid,
    ) -> Result<VotingView, CanonicalError> {
        let election = self.get(ctx, election_id).await?;
        if ctx.subject_id() > Uuid::from_u128(99) {
            return Err(ElectionResourceError::permission_denied()
                .with_reason("NOT_ELIGIBLE")
                .create());
        }
        Ok(VotingView {
            election_id: election.id,
            owner_tenant_id: election.owner_tenant_id,
            title: election.title,
            description: election.description,
            kind: election.kind,
            status: election.status,
            secrecy: election.secrecy,
            results_visibility: election.results_visibility,
            opens_at: election.opens_at,
            closes_at: election.closes_at,
            voter_limit: election.voter_limit,
            questions: election.questions,
        })
    }

    async fn get(
        &self,
        _: &SecurityContext,
        election_id: Uuid,
    ) -> Result<Election, CanonicalError> {
        let election = self.0.lock().unwrap().clone();
        if election.id == election_id {
            return Ok(election);
        }
        Err(ElectionResourceError::not_found("no such election")
            .with_resource(election_id.to_string())
            .create())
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
    fn ballot_schema(&self, method_type: &str) -> Option<Value> {
        Some(Self::find(method_type)?.ballot_schema())
    }

    fn check(
        &self,
        method_type: &str,
        config: &Value,
        options: &[Uuid],
        choice: &Value,
    ) -> Option<Result<(), String>> {
        let checked = Self::find(method_type)?.validate_choice(config, options, choice);
        Some(checked.map_err(|err| err.to_string()))
    }
}

/// The service and what stands around it.
pub struct World {
    pub service: Arc<BallotService>,
    pub store: Arc<SqlBallotStore>,
    pub events: Arc<Recorder>,
    pub elections: Arc<FakeElections>,
    pub db: Db,
}

pub async fn database() -> Db {
    let dsn = format!(
        "sqlite:file:vh_ballot_box_{}?mode=memory&cache=shared",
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
        Self::with(secrecy, &RecordingPdp::permitting()).await
    }

    pub async fn with(secrecy: Secrecy, pdp: &Arc<RecordingPdp>) -> Self {
        let db = database().await;
        let events = Arc::new(Recorder::default());
        let store = Arc::new(SqlBallotStore::new(
            Arc::new(DBProvider::<DbError>::new(db.clone())),
            Arc::clone(&events) as _,
            Arc::new(BallotSeal::new("the sealing key of the tests").unwrap()),
        ));
        let elections = Arc::new(FakeElections(Mutex::new(election(secrecy))));
        let service = Arc::new(BallotService::new(
            pdp.enforcer(),
            Arc::clone(&store) as _,
            Arc::clone(&elections) as _,
            Arc::new(Plugins),
        ));
        Self {
            service,
            store,
            events,
            elections,
            db,
        }
    }

    pub fn change(&self, change: impl FnOnce(&mut Election)) {
        change(&mut self.elections.0.lock().unwrap());
    }

    /// Voters whose ballots were announced.
    pub fn announced(&self) -> BTreeSet<Uuid> {
        let ballots = self.events.ballots.lock().unwrap();
        ballots.iter().map(|ballot| ballot.voter_id).collect()
    }
}

/// An open election with a single choice and a rating.
pub fn election(secrecy: Secrecy) -> Election {
    let now = Utc::now();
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
        kind: ElectionKind::Survey,
        status: ElectionStatus::Open,
        secrecy,
        opens_at: now - Duration::hours(1),
        closes_at: now + Duration::hours(1),
        quorum: Quorum {
            kind: QuorumKind::None,
            value: None,
        },
        results_visibility: ResultsVisibility::AfterRelease,
        voter_limit: Some(100),
        eligible_count: Some(99),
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

/// A complete ballot for `chair`.
pub fn ballot(chair: Uuid) -> NewBallot {
    NewBallot {
        choices: vec![
            Choice {
                question_id: CHAIR,
                value: json!({"option_id": chair}),
            },
            Choice {
                question_id: FOOD,
                value: json!({"ratings": {SOUP.to_string(): 4}}),
            },
        ],
    }
}
