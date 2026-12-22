//! Notification Manager on an in-memory SQLite database, with other gears, secrets,
//! endpoints and a mail relay that only remember what they were asked.

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;
use chrono::{DateTime, TimeDelta, TimeZone, Utc};
use sea_orm_migration::MigratorTrait;
use serde_json::{Map, Value, json};
use toolkit_canonical_errors::CanonicalError;
use toolkit_db::migration_runner::run_migrations_for_testing;
use toolkit_db::{ConnectOpts, DBProvider, DbError, connect_db};
use toolkit_security::{AccessScope, SecurityContext};
use uuid::Uuid;
use vh_elections_sdk::gts::events;
use vh_elections_sdk::models::{
    Election, ElectionKind, ElectionOption, ElectionStatus, Question, Quorum, QuorumKind,
    ResultsVisibility, Secrecy,
};
use vh_gear_support::testing::RecordingPdp;
use vh_notifications_sdk::models::{Delivery, ListQuery, Message, Webhook};
use vh_results_sdk::models::ElectionResults;

use super::dispatch::{Fact, Happened};
use super::mail::Mail;
use super::ports::{
    Contact, MailError, Mailer, NotificationStore, Outbound, Platform, Request, Secrets,
};
use super::sending::Channels;
use super::{Dispatcher, NotificationService, Sender};
use crate::infra::storage::SqlNotificationStore;
use crate::infra::storage::migrations::Migrator;

pub const ELECTION: Uuid = Uuid::from_u128(0xe1);
/// The organization, home of [`user`] and owner of [`webhook`].
pub const TENANT: Uuid = Uuid::from_u128(0x6e6f_7274_6862_4000_8000_0000_0000_0001);
/// A tenant below it, which owns the election.
pub const DEPARTMENT: Uuid = Uuid::from_u128(0x6e6f_7274_6862_4000_8000_0000_0000_0002);
pub const SECRET: &str = "a-secret-of-the-endpoint";
/// Requests per minute.
pub const LIMIT: u32 = 5;

/// Now; the store and the sender use the clock too.
pub fn now() -> DateTime<Utc> {
    Utc::now()
}

pub fn user() -> SecurityContext {
    SecurityContext::builder()
        .subject_id(Uuid::from_u128(1))
        .subject_tenant_id(TENANT)
        .build()
        .unwrap()
}

pub fn webhook() -> Webhook {
    Webhook {
        id: Uuid::from_u128(0xaa),
        owner_tenant_id: TENANT,
        name: "Results feed".to_owned(),
        url: "https://hooks.example.com/votes".to_owned(),
        event_types: vec![events::OPENED.to_owned(), events::RELEASED.to_owned()],
        enabled: true,
        credential_ref: Some("votehub-webhook-test".to_owned()),
        created_at: Utc.with_ymd_and_hms(2026, 5, 4, 12, 0, 0).unwrap(),
    }
}

pub fn election() -> Election {
    let at = now();
    Election {
        id: ELECTION,
        owner_tenant_id: DEPARTMENT,
        title: "Library board".to_owned(),
        description: String::new(),
        kind: ElectionKind::Poll,
        status: ElectionStatus::Released,
        secrecy: Secrecy::Open,
        results_visibility: ResultsVisibility::AfterRelease,
        opens_at: at,
        closes_at: at + TimeDelta::days(3),
        quorum: Quorum {
            kind: QuorumKind::None,
            value: None,
        },
        questions: vec![Question {
            id: Uuid::from_u128(0x10),
            title: "Chair".to_owned(),
            description: String::new(),
            position: 0,
            method_type: String::new(),
            method_config: json!({}),
            required: true,
            options: [(0x11, "Ada"), (0x12, "Grace")]
                .map(|(id, label)| ElectionOption {
                    position: 0,
                    id: Uuid::from_u128(id),
                    label: label.to_owned(),
                })
                .to_vec(),
        }],
        collection_group_id: None,
        eligible_groups: Vec::new(),
        eligible_count: Some(2),
        voter_limit: None,
        released_at: Some(at),
        released_by: None,
        created_at: at,
        updated_at: at,
    }
}

/// The other gears: one election with its results, and users with addresses.
pub struct FakePlatform {
    pub results: Mutex<ElectionResults>,
    pub contacts: Mutex<HashMap<Uuid, Contact>>,
}

#[async_trait]
impl Platform for FakePlatform {
    async fn lineage(&self, tenant_id: Uuid) -> Result<Vec<Uuid>, CanonicalError> {
        Ok(if tenant_id == DEPARTMENT {
            vec![DEPARTMENT, TENANT]
        } else {
            vec![tenant_id]
        })
    }

    async fn contacts(
        &self,
        _: Uuid,
        ids: &[Uuid],
    ) -> Result<HashMap<Uuid, Contact>, CanonicalError> {
        let mut all = self.contacts.lock().unwrap().clone();
        all.retain(|id, _| ids.contains(id));
        Ok(all)
    }

    async fn election(&self, id: Uuid) -> Result<Option<Election>, CanonicalError> {
        Ok((id == ELECTION).then(election))
    }

    async fn results(&self, _: Uuid) -> Result<ElectionResults, CanonicalError> {
        Ok(self.results.lock().unwrap().clone())
    }
}

#[derive(Default)]
pub struct FakeSecrets(pub Mutex<HashMap<Uuid, String>>);

#[async_trait]
impl Secrets for FakeSecrets {
    async fn put(&self, webhook: &Webhook, secret: String) -> Result<(), CanonicalError> {
        self.0.lock().unwrap().insert(webhook.id, secret);
        Ok(())
    }

    async fn get(&self, webhook: &Webhook) -> Result<Option<Vec<u8>>, CanonicalError> {
        let secret = self.0.lock().unwrap().get(&webhook.id).cloned();
        Ok(secret.map(String::into_bytes))
    }

    async fn delete(&self, webhook: &Webhook) -> Result<(), CanonicalError> {
        self.0.lock().unwrap().remove(&webhook.id);
        Ok(())
    }
}

/// Answers `200`, or what is queued first.
#[derive(Default)]
pub struct FakeOutbound {
    pub calls: Mutex<Vec<Request>>,
    pub answers: Mutex<VecDeque<Result<u16, String>>>,
}

#[async_trait]
impl Outbound for FakeOutbound {
    async fn post(&self, request: Request) -> Result<u16, String> {
        self.calls.lock().unwrap().push(request);
        self.answers.lock().unwrap().pop_front().unwrap_or(Ok(200))
    }
}

/// Takes every mail, or fails as queued first.
#[derive(Default)]
pub struct FakeMailer {
    pub sent: Mutex<Vec<Mail>>,
    pub failures: Mutex<VecDeque<MailError>>,
}

#[async_trait]
impl Mailer for FakeMailer {
    async fn send(&self, mail: &Mail) -> Result<(), MailError> {
        if let Some(failure) = self.failures.lock().unwrap().pop_front() {
            return Err(failure);
        }
        self.sent.lock().unwrap().push(mail.clone());
        Ok(())
    }
}

/// See the module.
pub struct World {
    pub store: SqlNotificationStore,
    pub platform: Arc<FakePlatform>,
    pub secrets: Arc<FakeSecrets>,
    pub outbound: Arc<FakeOutbound>,
    pub mailer: Arc<FakeMailer>,
    pub sender: Arc<Sender>,
    pub dispatcher: Dispatcher,
    pub db: Arc<DBProvider<DbError>>,
}

impl World {
    /// With retries after a minute and after an hour, and reminders a day ahead.
    pub async fn new() -> Self {
        let options = ConnectOpts {
            max_conns: Some(1),
            ..ConnectOpts::default()
        };
        let db = connect_db("sqlite::memory:", options).await.unwrap();
        run_migrations_for_testing(&db, Migrator::migrations())
            .await
            .unwrap();
        let db = Arc::new(DBProvider::<DbError>::new(db));
        let store = SqlNotificationStore::new(Arc::clone(&db));
        let results = json!({
            "election_id": ELECTION,
            "stage": "released",
            "quorum_met": true,
            "turnout": {
                "election_id": ELECTION, "eligible": 2, "participated": 2, "percent": 100.0,
                "updated_at": now(),
            },
            "questions": [{
                "question_id": Uuid::from_u128(0x10),
                "method_type": "",
                "outcome": {"counts": {(Uuid::from_u128(0x11).to_string()): 2}},
            }],
            "suppressed": false,
        });
        let platform = Arc::new(FakePlatform {
            results: Mutex::new(serde_json::from_value(results).unwrap()),
            contacts: Mutex::new(HashMap::from([(
                voter(1),
                Contact {
                    email: "maya@example.org".to_owned(),
                    name: "Maya".to_owned(),
                },
            )])),
        });
        let secrets = Arc::new(FakeSecrets::default());
        let outbound = Arc::new(FakeOutbound::default());
        let mailer = Arc::new(FakeMailer::default());
        let sender = Arc::new(Sender::new(
            Arc::new(store.clone()),
            Channels {
                platform: Arc::clone(&platform) as _,
                secrets: Arc::clone(&secrets) as _,
                outbound: Arc::clone(&outbound) as _,
                mailer: Some(Arc::clone(&mailer) as _),
            },
            vec![Duration::from_secs(60), Duration::from_secs(3600)],
            LIMIT,
            "https://vote.example".to_owned(),
        ));
        let dispatcher = Dispatcher::new(
            Arc::new(store.clone()),
            Arc::clone(&platform) as _,
            Some(TimeDelta::days(1)),
        );
        Self {
            store,
            platform,
            secrets,
            outbound,
            mailer,
            sender,
            dispatcher,
            db,
        }
    }

    pub fn service(&self, pdp: &Arc<RecordingPdp>) -> NotificationService {
        NotificationService::new(
            pdp.enforcer(),
            Arc::new(self.store.clone()),
            Arc::clone(&self.secrets) as _,
            Arc::clone(&self.sender),
            Vec::new(),
        )
    }

    /// Stores a webhook with [`SECRET`].
    pub async fn add(&self, webhook: &Webhook) {
        let everything = AccessScope::allow_all();
        self.store
            .insert_webhook(&everything, webhook)
            .await
            .unwrap();
        self.secrets.put(webhook, SECRET.to_owned()).await.unwrap();
    }

    pub async fn apply(&self, happened: &Happened) -> bool {
        self.dispatcher
            .apply(&self.store, happened, now())
            .await
            .unwrap()
    }

    /// Every delivery, the oldest first.
    pub async fn deliveries(&self) -> Vec<Delivery> {
        let everything = AccessScope::allow_all();
        let query = ListQuery {
            orderby: Some("created_at asc".to_owned()),
            ..ListQuery::default()
        };
        let page = self.store.deliveries(&everything, &query).await;
        page.unwrap().items
    }

    pub async fn messages(&self) -> Vec<Message> {
        let everything = AccessScope::allow_all();
        let all = ListQuery::default();
        let page = self.store.messages(&everything, &all).await;
        let mut items = page.unwrap().items;
        items.sort_by(|a, b| a.template.cmp(&b.template));
        items
    }
}

pub fn voter(n: u128) -> Uuid {
    Uuid::from_u128(0xb000 + n)
}

/// An event with the id `n`, just now.
pub fn happened(n: u128, fact: Fact) -> Happened {
    Happened {
        event_id: Uuid::from_u128(n),
        election_id: ELECTION,
        tenant_id: DEPARTMENT,
        at: now(),
        fact,
    }
}

pub fn lifecycle(event_type: &str) -> Fact {
    let mut data = Map::new();
    data.insert("election_id".to_owned(), Value::from(ELECTION.to_string()));
    Fact::Lifecycle {
        event_type: event_type.to_owned(),
        data,
        ended: event_type != events::OPENED,
    }
}

pub fn invited(n: u128, closes_in: TimeDelta) -> Fact {
    Fact::Invited {
        voter: voter(n),
        title: "Library board".to_owned(),
        closes_at: now() + closes_in,
    }
}
