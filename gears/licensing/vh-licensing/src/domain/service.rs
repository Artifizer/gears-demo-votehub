//! The Licensing service: the catalog and the plan each account holds.
//!
//! Every method first asks the PDP (docs/arch/authorization.md §4). The limits are
//! reported here and enforced from phase 7, when Election Manager schedules elections
//! against the projection onto License Enforcement and Quota Enforcement
//! (docs/arch/licensing.md §3.3); until then no election exists and usage is zero.

use std::sync::Arc;

use authz_resolver_sdk::{PolicyEnforcer, ResourceType};
use toolkit_canonical_errors::CanonicalError;
use toolkit_macros::domain_model;
use toolkit_security::{AccessScope, SecurityContext};
use uuid::Uuid;
use vh_gear_support::pep::{ACCESS_DENIED, RESOURCE_PROPERTIES};
use vh_licensing_sdk::gts::{CATALOG_TYPE, LICENSE_TYPE, actions};
use vh_licensing_sdk::models::{
    Catalog, License, Limits, NewAccount, Plan, PlanChange, PlanId, Usage,
};
use vh_licensing_sdk::{CatalogResourceError, LicenseResourceError};

use super::ports::{AccountPlan, Accounts, Overrides, PlanStore, PortError};

/// PEP descriptor of the catalog.
pub const CATALOG: ResourceType = ResourceType::from_static(CATALOG_TYPE, RESOURCE_PROPERTIES);
/// PEP descriptor of a licence.
pub const LICENSE: ResourceType = ResourceType::from_static(LICENSE_TYPE, RESOURCE_PROPERTIES);

/// Licensing operations behind [`vh_licensing_sdk::LicensingApi`].
#[domain_model]
pub struct LicensingService {
    enforcer: PolicyEnforcer,
    plans: Vec<Plan>,
    default_plan: PlanId,
    store: Arc<dyn PlanStore>,
    accounts: Arc<dyn Accounts>,
}

impl LicensingService {
    /// A service over a validated catalog.
    #[must_use]
    pub fn new(
        enforcer: PolicyEnforcer,
        plans: Vec<Plan>,
        default_plan: PlanId,
        store: Arc<dyn PlanStore>,
        accounts: Arc<dyn Accounts>,
    ) -> Self {
        Self {
            enforcer,
            plans,
            default_plan,
            store,
            accounts,
        }
    }

    /// See [`vh_licensing_sdk::LicensingApi::get_catalog`].
    ///
    /// # Errors
    /// `PermissionDenied`.
    pub async fn catalog(&self, ctx: &SecurityContext) -> Result<Catalog, CanonicalError> {
        vh_gear_support::authorize(&self.enforcer, ctx, &CATALOG, actions::GET, None, || {
            CatalogResourceError::permission_denied()
                .with_reason(ACCESS_DENIED)
                .create()
        })
        .await?;
        Ok(Catalog {
            plans: self.plans.clone(),
        })
    }

    /// See [`vh_licensing_sdk::LicensingApi::get_license`]. Staff of a faculty read the
    /// licence of their organization: the permission is asked for anywhere in it.
    ///
    /// # Errors
    /// `PermissionDenied`, `Internal`.
    pub async fn license(&self, ctx: &SecurityContext) -> Result<License, CanonicalError> {
        vh_gear_support::authorize(&self.enforcer, ctx, &LICENSE, actions::GET, None, denied)
            .await?;
        let account = self.account(ctx).await?;
        let held = self
            .store
            .find(&AccessScope::for_tenant(account), account)
            .await
            .map_err(|err| internal(&err))?;
        self.describe(account, held)
    }

    /// See [`vh_licensing_sdk::LicensingApi::change_plan`].
    ///
    /// # Errors
    /// `PermissionDenied`, `Internal`.
    pub async fn change_plan(
        &self,
        ctx: &SecurityContext,
        change: PlanChange,
    ) -> Result<License, CanonicalError> {
        let account = self.account(ctx).await?;
        let scope = self.authorize_update(ctx, account).await?;
        let held = self
            .store
            .assign(&scope, account, change.plan, ctx.subject_id())
            .await
            .map_err(|err| internal(&err))?;
        tracing::info!(account_id = %account, plan = ?change.plan, "account plan changed");
        self.describe(account, Some(held))
    }

    /// See [`vh_licensing_sdk::LicensingApi::provision_account`].
    ///
    /// # Errors
    /// `PermissionDenied`, `Internal`.
    pub async fn provision(
        &self,
        ctx: &SecurityContext,
        account: NewAccount,
    ) -> Result<License, CanonicalError> {
        let scope = self.authorize_update(ctx, account.account_id).await?;
        let held = self
            .store
            .assign_if_absent(
                &scope,
                account.account_id,
                self.default_plan,
                ctx.subject_id(),
            )
            .await
            .map_err(|err| internal(&err))?;
        self.describe(account.account_id, Some(held))
    }

    async fn account(&self, ctx: &SecurityContext) -> Result<Uuid, CanonicalError> {
        self.accounts
            .account_of(ctx.subject_tenant_id())
            .await
            .map_err(|err| internal(&err))
    }

    async fn authorize_update(
        &self,
        ctx: &SecurityContext,
        account: Uuid,
    ) -> Result<AccessScope, CanonicalError> {
        vh_gear_support::pep::authorize_in_tenant(
            &self.enforcer,
            ctx,
            &LICENSE,
            actions::UPDATE,
            account,
            denied,
        )
        .await
    }

    fn describe(
        &self,
        account_id: Uuid,
        held: Option<AccountPlan>,
    ) -> Result<License, CanonicalError> {
        let (plan_id, overrides, changed_at) = held
            .map_or((self.default_plan, Overrides::default(), None), |held| {
                (held.plan, held.overrides, Some(held.assigned_at))
            });
        let plan = self
            .plans
            .iter()
            .find(|plan| plan.id == plan_id)
            .ok_or_else(|| internal(&PortError(format!("no plan {plan_id:?} in the catalog"))))?;
        let (limits, overridden) = effective(plan.limits, overrides);
        Ok(License {
            account_id,
            plan: plan_id,
            limits,
            overridden,
            usage: Usage {
                active_elections: 0,
            },
            changed_at,
        })
    }
}

/// The plan's limits with the overrides applied, and the names of the overridden ones
/// (VH-LIC-003).
fn effective(plan: Limits, overrides: Overrides) -> (Limits, Vec<String>) {
    let mut overridden = Vec::new();
    let mut note = |set: bool, name: &str| {
        if set {
            overridden.push(name.to_owned());
        }
    };
    note(
        overrides.voters_per_election.is_some(),
        "voters_per_election",
    );
    note(overrides.active_elections.is_some(), "active_elections");
    note(overrides.secret_ballots.is_some(), "secret_ballots");
    let limits = Limits {
        voters_per_election: overrides
            .voters_per_election
            .unwrap_or(plan.voters_per_election),
        active_elections: overrides.active_elections.unwrap_or(plan.active_elections),
        secret_ballots: overrides.secret_ballots.unwrap_or(plan.secret_ballots),
    };
    (limits, overridden)
}

fn denied() -> CanonicalError {
    LicenseResourceError::permission_denied()
        .with_reason(ACCESS_DENIED)
        .create()
}

fn internal(err: &PortError) -> CanonicalError {
    tracing::warn!(error = %err, "licensing operation failed");
    CanonicalError::internal("the licensing service failed").create()
}

#[cfg(test)]
#[path = "service_tests.rs"]
mod service_tests;
