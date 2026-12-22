//! Plans as product administrators see and change them.

use vh_gear_support::admin::Provider;
use vh_gear_support::testing::{
    RecordingPdp, admin_edit, assert_shows_only_its_fields, user_context,
};
use vh_product_admin_sdk::AdminResourcesV1;

use super::*;
use crate::config::LicensingConfig;
use crate::domain::ports::PlanStore;
use crate::infra::storage::repo::repo_tests::database;
use crate::infra::storage::{SqlPlanStore, SqlUsageStore};

const ACCOUNT: Uuid = Uuid::from_u128(1);

struct Accounts;

#[async_trait]
impl crate::domain::ports::Accounts for Accounts {
    async fn account_of(&self, tenant_id: Uuid) -> Result<Uuid, crate::domain::ports::PortError> {
        Ok(tenant_id)
    }
}

/// A provider over one account on the smallest plan.
async fn provider() -> (Provider, SqlPlanStore) {
    let db = database().await;
    let plans = SqlPlanStore::new(Arc::clone(&db));
    let scope = AccessScope::allow_all();
    plans
        .assign(&scope, ACCOUNT, PlanId::ShowOfHands, ACCOUNT)
        .await
        .unwrap();
    let config = LicensingConfig::default();
    let service = Arc::new(LicensingService::new(
        RecordingPdp::permitting().enforcer(),
        config.catalog,
        config.default_plan,
        Arc::new(plans.clone()),
        Arc::new(SqlUsageStore::new(Arc::clone(&db))),
        Arc::new(Accounts),
    ));
    let view = Arc::new(AdminPlans { db, service });
    let provider = Provider::new("licensing", RecordingPdp::permitting().enforcer())
        .view(&ADMIN_ACCOUNT_PLAN, Arc::clone(&view) as _)
        .figures_from(view);
    (provider, plans)
}

#[tokio::test]
async fn a_plan_and_its_overrides_are_changed_and_an_override_is_given_back() {
    let ((provider, _), ctx) = (provider().await, user_context());
    let type_id = ADMIN_ACCOUNT_PLAN.type_id;
    let before = provider.get(&ctx, type_id, ACCOUNT).await.unwrap();
    assert_shows_only_its_fields(&ADMIN_ACCOUNT_PLAN, &before);
    let plan_limit = before.data["voters_per_election"].clone();

    let more = json!({"overrides": {"voters_per_election": 5000, "secret_ballots": true}});
    let more = admin_edit(before.version, 1, more);
    let done = provider.update(&ctx, type_id, ACCOUNT, more).await.unwrap();
    assert_eq!(done.item.data["voters_per_election"], 5000);
    assert_eq!(done.item.data["secret_ballots"], true);

    let back = json!({"plan_id": "town_hall", "overrides": {"voters_per_election": null}});
    let back = admin_edit(done.item.version, 2, back);
    let done = provider.update(&ctx, type_id, ACCOUNT, back).await.unwrap();
    assert_eq!(done.item.data["plan_id"], "town_hall");
    assert_eq!(done.item.data["overrides"], json!({"secret_ballots": true}));
    assert_ne!(done.item.data["voters_per_election"], 5000);
    assert_ne!(done.item.data["voters_per_election"], plan_limit);

    let figures = provider.figures(&ctx, NaiveDate::MIN).await.unwrap();
    assert_eq!(figures.accounts_per_plan["town_hall"], 1);
}

#[tokio::test]
async fn unknown_plans_and_limits_are_refused() {
    let ((provider, _), ctx) = (provider().await, user_context());
    for patch in [
        json!({"plan_id": "gold"}),
        json!({"overrides": {"storage": 1}}),
        json!({"overrides": {"active_elections": -1}}),
        json!({"overrides": null}),
        json!({"active_elections": 9}),
    ] {
        let edit = admin_edit(0, 1, patch.clone());
        let refused = provider
            .update(&ctx, ADMIN_ACCOUNT_PLAN.type_id, ACCOUNT, edit)
            .await;
        assert!(
            matches!(refused, Err(CanonicalError::InvalidArgument { .. })),
            "{patch}: {refused:?}"
        );
    }
}

#[tokio::test]
async fn a_plan_the_organization_changed_meanwhile_is_not_overwritten() {
    let ((provider, plans), ctx) = (provider().await, user_context());
    let type_id = ADMIN_ACCOUNT_PLAN.type_id;
    let version = provider.get(&ctx, type_id, ACCOUNT).await.unwrap().version;
    let scope = AccessScope::allow_all();
    plans
        .assign(&scope, ACCOUNT, PlanId::Referendum, ACCOUNT)
        .await
        .unwrap();
    let edit = admin_edit(version, 1, json!({"plan_id": "town_hall"}));
    let refused = provider.update(&ctx, type_id, ACCOUNT, edit).await;
    assert!(matches!(refused, Err(CanonicalError::Aborted { .. })));
}
