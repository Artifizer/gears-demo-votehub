//! Every method asks the PDP for the resource type and action of
//! docs/arch/authorization.md §4; plans are assigned to the caller's account.

use std::collections::BTreeSet;
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use toolkit_canonical_errors::CanonicalError;
use toolkit_gts::gts_id;
use toolkit_security::AccessScope;
use uuid::Uuid;
use vh_gear_support::testing::{RecordingPdp, user_context};
use vh_licensing_sdk::LicensingApi;
use vh_licensing_sdk::models::{ActiveElection, Limits, NewAccount, PlanChange, PlanId};

use super::effective;
use crate::config::LicensingConfig;
use crate::contract::LicensingLocalClient;
use crate::domain::LicensingService;
use crate::domain::ports::{AccountPlan, Accounts, Overrides, PlanStore, PortError, UsageStore};

const LICENSE: &str = gts_id!("vh.votehub.licensing.license.v1~");
/// The account of every tenant in these tests.
const ACCOUNT: Uuid = Uuid::from_u128(0x77);

struct OneAccount;

#[async_trait]
impl Accounts for OneAccount {
    async fn account_of(&self, _tenant_id: Uuid) -> Result<Uuid, PortError> {
        Ok(ACCOUNT)
    }
}

#[derive(Default)]
struct MemoryStore(Mutex<Vec<AccountPlan>>);

#[async_trait]
impl PlanStore for MemoryStore {
    async fn find(
        &self,
        _scope: &AccessScope,
        account_id: Uuid,
    ) -> Result<Option<AccountPlan>, PortError> {
        Ok(self
            .0
            .lock()
            .unwrap()
            .iter()
            .find(|p| p.account_id == account_id)
            .cloned())
    }

    async fn assign(
        &self,
        _scope: &AccessScope,
        account_id: Uuid,
        plan: PlanId,
        assigned_by: Uuid,
    ) -> Result<AccountPlan, PortError> {
        let row = AccountPlan {
            account_id,
            plan,
            overrides: Overrides::default(),
            assigned_by,
            assigned_at: DateTime::<Utc>::UNIX_EPOCH,
            revision: 0,
            last_admin_edit: None,
        };
        let mut rows = self.0.lock().unwrap();
        rows.retain(|p| p.account_id != account_id);
        rows.push(row.clone());
        Ok(row)
    }

    async fn replace(&self, _: &AccessScope, held: &AccountPlan) -> Result<bool, PortError> {
        let mut rows = self.0.lock().unwrap();
        let row = rows
            .iter_mut()
            .find(|p| p.account_id == held.account_id && p.revision == held.revision);
        let Some(row) = row else {
            return Ok(false);
        };
        *row = AccountPlan {
            revision: held.revision + 1,
            ..held.clone()
        };
        Ok(true)
    }

    async fn assign_if_absent(
        &self,
        scope: &AccessScope,
        account_id: Uuid,
        plan: PlanId,
        assigned_by: Uuid,
    ) -> Result<AccountPlan, PortError> {
        if let Some(held) = self.find(scope, account_id).await? {
            return Ok(held);
        }
        self.assign(scope, account_id, plan, assigned_by).await
    }
}

#[derive(Default)]
struct MemoryUsage(Mutex<BTreeSet<Uuid>>);

#[async_trait]
impl UsageStore for MemoryUsage {
    async fn active_elections(&self, _: &AccessScope, _: Uuid) -> Result<u32, PortError> {
        Ok(u32::try_from(self.0.lock().unwrap().len()).unwrap())
    }

    async fn allocate(
        &self,
        _: &AccessScope,
        _: Uuid,
        election_id: Uuid,
        limit: u32,
    ) -> Result<bool, PortError> {
        let mut held = self.0.lock().unwrap();
        let fits = held.contains(&election_id) || held.len() < limit as usize;
        if fits {
            held.insert(election_id);
        }
        Ok(fits)
    }

    async fn give_back(&self, _: &AccessScope, election_id: Uuid) -> Result<(), PortError> {
        self.0.lock().unwrap().remove(&election_id);
        Ok(())
    }
}

fn active(n: u128) -> ActiveElection {
    ActiveElection {
        tenant_id: Uuid::from_u128(0x78),
        election_id: Uuid::from_u128(n),
    }
}

fn client(pdp: &Arc<RecordingPdp>) -> LicensingLocalClient {
    let config = LicensingConfig::default();
    LicensingLocalClient::new(Arc::new(LicensingService::new(
        pdp.enforcer(),
        config.catalog,
        config.default_plan,
        Arc::new(MemoryStore::default()),
        Arc::new(MemoryUsage::default()),
        Arc::new(OneAccount),
    )))
}

#[tokio::test]
async fn every_method_asks_the_pdp() {
    let pdp = RecordingPdp::permitting();
    let api = client(&pdp);
    let change = PlanChange {
        plan: PlanId::TownHall,
    };
    let account = NewAccount {
        account_id: Uuid::from_u128(9),
    };
    api.get_catalog(user_context()).await.unwrap();
    api.get_license(user_context()).await.unwrap();
    api.change_plan(user_context(), change).await.unwrap();
    api.provision_account(user_context(), account)
        .await
        .unwrap();
    api.get_tenant_license(user_context(), ACCOUNT)
        .await
        .unwrap();
    api.allocate_active_election(user_context(), active(1))
        .await
        .unwrap();
    api.return_active_election(user_context(), Uuid::from_u128(1))
        .await
        .unwrap();
    let expected: Vec<(String, String)> = [
        (gts_id!("vh.votehub.licensing.catalog.v1~"), "get"),
        (LICENSE, "get"),
        (LICENSE, "update"),
        (LICENSE, "update"),
        (LICENSE, "get"),
        (LICENSE, "allocate"),
        (LICENSE, "allocate"),
    ]
    .into_iter()
    .map(|(r, a)| (r.to_owned(), a.to_owned()))
    .collect();
    assert_eq!(pdp.asked(), expected);
}

#[tokio::test]
async fn a_refusal_is_permission_denied_everywhere() {
    let api = client(&RecordingPdp::denying());
    let change = PlanChange {
        plan: PlanId::TownHall,
    };
    let account = NewAccount {
        account_id: Uuid::from_u128(9),
    };
    let refusals = [
        api.get_catalog(user_context()).await.err(),
        api.get_license(user_context()).await.err(),
        api.change_plan(user_context(), change).await.err(),
        api.provision_account(user_context(), account).await.err(),
        api.get_tenant_license(user_context(), ACCOUNT).await.err(),
        api.allocate_active_election(user_context(), active(1))
            .await
            .err(),
        api.return_active_election(user_context(), Uuid::from_u128(1))
            .await
            .err(),
    ];
    for refusal in refusals {
        assert!(
            matches!(refusal, Some(CanonicalError::PermissionDenied { .. })),
            "{refusal:?}"
        );
    }
}

#[tokio::test]
async fn an_account_starts_on_the_default_plan_and_can_switch() {
    let api = client(&RecordingPdp::permitting());
    let before = api.get_license(user_context()).await.unwrap();
    assert_eq!(before.account_id, ACCOUNT);
    assert_eq!(before.plan, PlanId::ShowOfHands);
    assert_eq!(before.changed_at, None);
    api.change_plan(
        user_context(),
        PlanChange {
            plan: PlanId::Referendum,
        },
    )
    .await
    .unwrap();
    let after = api.get_license(user_context()).await.unwrap();
    assert_eq!(after.plan, PlanId::Referendum);
    assert_eq!(after.limits.voters_per_election, 10_000);
    assert!(after.changed_at.is_some());
}

#[tokio::test]
async fn provisioning_keeps_a_plan_the_account_holds() {
    let api = client(&RecordingPdp::permitting());
    api.change_plan(
        user_context(),
        PlanChange {
            plan: PlanId::TownHall,
        },
    )
    .await
    .unwrap();
    let again = api
        .provision_account(
            user_context(),
            NewAccount {
                account_id: ACCOUNT,
            },
        )
        .await
        .unwrap();
    assert_eq!(again.plan, PlanId::TownHall);
}

#[test]
fn overrides_win_over_the_plan_and_are_named() {
    let plan = Limits {
        voters_per_election: 25,
        active_elections: 1,
        secret_ballots: false,
    };
    let overrides = Overrides {
        active_elections: Some(3),
        secret_ballots: Some(true),
        ..Overrides::default()
    };
    let (limits, names) = effective(plan, overrides);
    assert_eq!(limits.voters_per_election, 25);
    assert_eq!(limits.active_elections, 3);
    assert!(limits.secret_ballots);
    assert_eq!(names, ["active_elections", "secret_ballots"]);
}

#[tokio::test]
async fn the_free_plan_holds_one_active_election() {
    let api = client(&RecordingPdp::permitting());
    let taken = api
        .allocate_active_election(user_context(), active(1))
        .await
        .unwrap();
    assert_eq!(
        (taken.account_id, taken.usage.active_elections),
        (ACCOUNT, 1)
    );
    let refused = api
        .allocate_active_election(user_context(), active(2))
        .await;
    assert!(
        matches!(refused, Err(CanonicalError::ResourceExhausted { .. })),
        "{refused:?}"
    );
    api.return_active_election(user_context(), Uuid::from_u128(1))
        .await
        .unwrap();
    let license = api.get_license(user_context()).await.unwrap();
    assert_eq!(license.usage.active_elections, 0);
}
