//! What the domain needs from storage and Tenant Resolver.

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use toolkit_macros::domain_model;
use toolkit_security::AccessScope;
use uuid::Uuid;
use vh_licensing_sdk::models::PlanId;

/// A dependency failed.
#[domain_model]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PortError(pub String);

impl std::fmt::Display for PortError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

/// Limits a product administrator set for one account; absent fields follow the plan.
#[domain_model]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Overrides {
    /// Voters per election.
    pub voters_per_election: Option<u32>,
    /// Active elections.
    pub active_elections: Option<u32>,
    /// Secret ballots.
    pub secret_ballots: Option<bool>,
}

/// The plan assigned to an account.
#[domain_model]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccountPlan {
    /// The account's tenant.
    pub account_id: Uuid,
    /// Plan.
    pub plan: PlanId,
    /// Overrides on top of the plan; a plan change keeps them.
    pub overrides: Overrides,
    /// Who assigned the plan.
    pub assigned_by: Uuid,
    /// When.
    pub assigned_at: DateTime<Utc>,
}

/// Stored account plans.
#[async_trait]
pub trait PlanStore: Send + Sync {
    /// The account's plan, if `scope` lets it be seen.
    async fn find(
        &self,
        scope: &AccessScope,
        account_id: Uuid,
    ) -> Result<Option<AccountPlan>, PortError>;

    /// Assigns the plan, keeping the account's overrides.
    async fn assign(
        &self,
        scope: &AccessScope,
        account_id: Uuid,
        plan: PlanId,
        assigned_by: Uuid,
    ) -> Result<AccountPlan, PortError>;

    /// Assigns the plan unless the account has one; returns the plan in force.
    async fn assign_if_absent(
        &self,
        scope: &AccessScope,
        account_id: Uuid,
        plan: PlanId,
        assigned_by: Uuid,
    ) -> Result<AccountPlan, PortError>;
}

/// Finds the account of a tenant.
#[async_trait]
pub trait Accounts: Send + Sync {
    /// The organization the tenant belongs to.
    async fn account_of(&self, tenant_id: Uuid) -> Result<Uuid, PortError>;
}
