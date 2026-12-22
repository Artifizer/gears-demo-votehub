//! Product Admin over an in-memory database and a gear with one resource.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use chrono::{DateTime, NaiveDate, Utc};
use sea_orm_migration::MigratorTrait;
use serde_json::json;
use toolkit_canonical_errors::CanonicalError;
use toolkit_db::migration_runner::run_migrations_for_testing;
use toolkit_db::{ConnectOpts, DBProvider, DbError, connect_db};
use toolkit_gts::gts_id;
use toolkit_security::{AccessScope, SecurityContext};
use uuid::Uuid;
use vh_gear_support::admin::{AdminType, AdminView, Edit, FigureSource, Provider, Seen, value};
use vh_gear_support::testing::RecordingPdp;
use vh_product_admin_sdk::AdminResourcesV1;
use vh_product_admin_sdk::models::{AdminFigures, AdminItem, AdminPage, AdminQuery};

use super::ProductAdminService;
use super::ports::{Directory, Providers, Tenant};
use super::service::Around;
use crate::infra::storage::SqlAuditStore;
use crate::infra::storage::migrations::Migrator;

/// The resource type of the gear.
pub const ELECTION: AdminType = AdminType {
    type_id: gts_id!("vh.votehub.admin.election.v1~"),
    display_name: "Elections",
    fields: &["title", "status"],
    details: &["options"],
    editable: &["title", "options"],
    searchable: &["title"],
    filterable: &[],
};
/// The resource.
pub const ID: Uuid = Uuid::from_u128(0xe1);
/// The root tenant.
pub const ROOT: Uuid = Uuid::from_u128(0x100);
/// The organization that owns the resource.
pub const OWNER: Uuid = Uuid::from_u128(0x200);

/// The gear: one election, and answers that can get lost.
pub struct Gear {
    state: Mutex<(AdminItem, Option<Uuid>)>,
    /// The next change is applied, but its answer does not arrive.
    pub loses_answer: AtomicBool,
    /// The gear does not answer at all.
    pub is_down: AtomicBool,
}

impl Gear {
    fn new() -> Self {
        let data = json!({"title": "Council", "status": "draft", "options": {"a": 1}});
        Self {
            state: Mutex::new((ELECTION.item(ID, OWNER, 1, data), None)),
            loses_answer: AtomicBool::new(false),
            is_down: AtomicBool::new(false),
        }
    }

    pub fn title(&self) -> String {
        let state = self.state.lock().unwrap();
        state.0.data["title"].as_str().unwrap().to_owned()
    }

    pub fn version(&self) -> u64 {
        self.state.lock().unwrap().0.version
    }
}

fn unavailable() -> CanonicalError {
    CanonicalError::service_unavailable().create()
}

#[async_trait]
impl AdminView for Gear {
    async fn list(&self, _: &AccessScope, _: &AdminQuery) -> Result<AdminPage, CanonicalError> {
        Ok(AdminPage {
            items: vec![self.state.lock().unwrap().0.clone()],
            next_cursor: None,
        })
    }

    async fn get(&self, _: &AccessScope, id: Uuid) -> Result<Option<Seen>, CanonicalError> {
        if self.is_down.load(Ordering::SeqCst) {
            return Err(unavailable());
        }
        let (item, last_edit) = self.state.lock().unwrap().clone();
        Ok((id == ID).then_some(Seen { item, last_edit }))
    }

    async fn update(&self, edit: Edit<'_>) -> Result<AdminItem, CanonicalError> {
        let mut state = self.state.lock().unwrap();
        if let Some(title) = value::<String>(edit.fields, "title")? {
            state.0.data["title"] = json!(title);
        }
        state.0.version += 1;
        state.1 = Some(edit.key);
        if self.loses_answer.swap(false, Ordering::SeqCst) {
            return Err(unavailable());
        }
        Ok(state.0.clone())
    }
}

#[async_trait]
impl FigureSource for Gear {
    async fn figures(&self, _: &AccessScope, _: NaiveDate) -> Result<AdminFigures, CanonicalError> {
        Ok(AdminFigures {
            total_elections: 1,
            ..AdminFigures::default()
        })
    }
}

struct OneProvider(Arc<dyn AdminResourcesV1>);

#[async_trait]
impl Providers for OneProvider {
    async fn all(&self) -> Result<Vec<Arc<dyn AdminResourcesV1>>, CanonicalError> {
        Ok(vec![Arc::clone(&self.0)])
    }
}

/// One organization with a department, and two users in each tenant.
struct People;

#[async_trait]
impl Directory for People {
    async fn tenants(
        &self,
        _: &SecurityContext,
        root: Uuid,
    ) -> Result<Vec<Tenant>, CanonicalError> {
        assert_eq!(root, ROOT);
        let tenant = |id, is_organization| Tenant {
            id,
            is_organization,
            created_at: Utc::now(),
        };
        Ok(vec![
            tenant(OWNER, true),
            tenant(Uuid::from_u128(0x201), false),
        ])
    }

    async fn users(&self, _: &SecurityContext, tenants: &[Uuid]) -> Result<u64, CanonicalError> {
        Ok(2 * tenants.len() as u64)
    }
}

/// See the module.
pub struct World {
    pub service: Arc<ProductAdminService>,
    pub audit: SqlAuditStore,
    pub gear: Arc<Gear>,
}

impl World {
    pub async fn new() -> Self {
        Self::with(&RecordingPdp::permitting()).await
    }

    pub async fn with(pdp: &Arc<RecordingPdp>) -> Self {
        let options = ConnectOpts {
            max_conns: Some(1),
            min_conns: Some(1),
            ..ConnectOpts::default()
        };
        let db = connect_db("sqlite::memory:", options).await.unwrap();
        run_migrations_for_testing(&db, Migrator::migrations())
            .await
            .unwrap();
        let audit = SqlAuditStore(Arc::new(DBProvider::<DbError>::new(db)));
        let gear = Arc::new(Gear::new());
        let provider = Provider::new("elections", RecordingPdp::permitting().enforcer())
            .view(&ELECTION, Arc::clone(&gear) as _)
            .figures_from(Arc::clone(&gear) as _);
        let around = Around {
            providers: Arc::new(OneProvider(Arc::new(provider))),
            directory: Arc::new(People),
            audit: Arc::new(audit.clone()),
        };
        let identity = SecurityContext::builder()
            .subject_id(Uuid::from_u128(0x5e))
            .subject_tenant_id(ROOT)
            .build()
            .unwrap();
        Self {
            service: Arc::new(ProductAdminService::new(pdp.enforcer(), around, identity)),
            audit,
            gear,
        }
    }
}

/// Later than anything that has happened.
pub fn later() -> DateTime<Utc> {
    Utc::now() + chrono::TimeDelta::minutes(1)
}
