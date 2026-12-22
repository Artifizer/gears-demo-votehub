//! The Election Manager service.
//!
//! Every method first asks the PDP (resource type and action as in
//! docs/arch/authorization.md §4) and works on the rows the returned scope permits: an
//! election outside it does not exist for the caller. The state machine is in
//! [`super::transitions`], the work of the clock in [`super::scheduler`].

use std::sync::Arc;

use authz_resolver_sdk::{PolicyEnforcer, ResourceType};
use chrono::{DateTime, SubsecRound, Utc};
use serde_json::{Value, json};
use toolkit_canonical_errors::CanonicalError;
use toolkit_macros::domain_model;
use toolkit_security::{AccessScope, SecurityContext};
use uuid::Uuid;
use vh_elections_sdk::ElectionResourceError;
use vh_elections_sdk::gts::{ELECTION_TYPE, ELIGIBILITY_TYPE, actions};
use vh_elections_sdk::models::{
    Election, ElectionOption, ElectionPage, ElectionPatch, ElectionStatus, Eligibility,
    EligibilityQuery, ListQuery, NewElection, NewQuestion, Question, SnapshotMembership,
    VoterElectionPage, VotingView,
};
use vh_gear_support::pep::{ACCESS_DENIED, COLLECTED_PROPERTIES, permits_in_collection};

use super::ports::{Change, ElectionStore, Methods, Platform, Results, Stored};
use super::rules::{self, Violation};
use super::transitions::By;

/// PEP descriptor of an election.
pub const ELECTION: ResourceType = ResourceType::from_static(ELECTION_TYPE, COLLECTED_PROPERTIES);
/// PEP descriptor of an election's eligibility.
pub const ELIGIBILITY: ResourceType =
    ResourceType::from_static(ELIGIBILITY_TYPE, COLLECTED_PROPERTIES);

/// Reason of a refusal to a user who is not in the snapshot (VH-AUD-011).
const NOT_ELIGIBLE: &str = "NOT_ELIGIBLE";
/// Voters per page of the eligibility endpoint.
const DEFAULT_VOTERS: u64 = 100;
const MAX_VOTERS: u64 = 1000;

/// Election Manager operations behind [`vh_elections_sdk::ElectionsApi`].
#[domain_model]
pub struct ElectionService {
    enforcer: PolicyEnforcer,
    pub(super) store: Arc<dyn ElectionStore>,
    pub(super) platform: Arc<dyn Platform>,
    pub(super) methods: Arc<dyn Methods>,
    pub(super) results: Arc<dyn Results>,
}

impl ElectionService {
    /// A service that asks `enforcer` before every operation.
    #[must_use]
    pub fn new(
        enforcer: PolicyEnforcer,
        store: Arc<dyn ElectionStore>,
        platform: Arc<dyn Platform>,
        methods: Arc<dyn Methods>,
        results: Arc<dyn Results>,
    ) -> Self {
        Self {
            enforcer,
            store,
            platform,
            methods,
            results,
        }
    }

    async fn authorize(
        &self,
        ctx: &SecurityContext,
        resource: &ResourceType,
        action: &str,
        id: Option<Uuid>,
    ) -> Result<AccessScope, CanonicalError> {
        vh_gear_support::authorize(&self.enforcer, ctx, resource, action, id, || {
            denied(ACCESS_DENIED)
        })
        .await
    }

    async fn find(&self, scope: &AccessScope, id: Uuid) -> Result<Stored, CanonicalError> {
        self.store
            .find(scope, id)
            .await?
            .ok_or_else(|| not_found(id))
    }

    /// See [`vh_elections_sdk::ElectionsApi::create_election`].
    ///
    /// # Errors
    /// `InvalidArgument`, `PermissionDenied`, `Internal`.
    pub async fn create(
        &self,
        ctx: &SecurityContext,
        new: NewElection,
    ) -> Result<Election, CanonicalError> {
        let tenant_id = new.owner_tenant_id.unwrap_or(ctx.subject_tenant_id());
        let scope = vh_gear_support::pep::authorize_in_tenant(
            &self.enforcer,
            ctx,
            &ELECTION,
            actions::CREATE,
            tenant_id,
            || denied(ACCESS_DENIED),
        )
        .await?;
        let collection = match new.collection_group_id {
            Some(collection) => collection,
            None => self.platform.default_collection(tenant_id).await?,
        };
        if !permits_in_collection(&scope, tenant_id, Some(collection)) {
            return Err(denied(ACCESS_DENIED));
        }
        let now = now();
        let election = Election {
            id: Uuid::new_v4(),
            owner_tenant_id: tenant_id,
            collection_group_id: Some(collection),
            title: new.title.trim().to_owned(),
            description: new.description,
            kind: new.kind,
            status: ElectionStatus::Draft,
            secrecy: new.secrecy,
            opens_at: new.opens_at.trunc_subsecs(6),
            closes_at: new.closes_at.trunc_subsecs(6),
            quorum: new.quorum,
            results_visibility: new.results_visibility,
            voter_limit: None,
            eligible_groups: new.eligible_groups,
            questions: questions(new.questions),
            eligible_count: None,
            created_at: now,
            updated_at: now,
            released_at: None,
            released_by: None,
        };
        self.check_definition(&election).await?;
        // First: a collection with elections in it cannot be deleted.
        self.platform
            .join_collection(collection, election.id)
            .await?;
        if let Err(err) = self.store.insert(&scope, &election).await {
            self.leave_collection(&election).await;
            return Err(err.into());
        }
        Ok(election)
    }

    /// See [`vh_elections_sdk::ElectionsApi::list_elections`].
    ///
    /// # Errors
    /// `InvalidArgument`, `PermissionDenied`, `Internal`.
    pub async fn list(
        &self,
        ctx: &SecurityContext,
        query: ListQuery,
    ) -> Result<ElectionPage, CanonicalError> {
        let scope = self.authorize(ctx, &ELECTION, actions::LIST, None).await?;
        Ok(self.store.list(&scope, &query).await?)
    }

    /// See [`vh_elections_sdk::ElectionsApi::get_election`].
    ///
    /// # Errors
    /// `NotFound`, `PermissionDenied`, `Internal`.
    pub async fn get(&self, ctx: &SecurityContext, id: Uuid) -> Result<Election, CanonicalError> {
        let scope = self
            .authorize(ctx, &ELECTION, actions::GET, Some(id))
            .await?;
        Ok(self.find(&scope, id).await?.election)
    }

    /// See [`vh_elections_sdk::ElectionsApi::update_election`].
    ///
    /// # Errors
    /// `InvalidArgument`, `NotFound`, `FailedPrecondition`, `PermissionDenied`,
    /// `Aborted` after a concurrent change, `Internal`.
    pub async fn update(
        &self,
        ctx: &SecurityContext,
        id: Uuid,
        patch: ElectionPatch,
    ) -> Result<Election, CanonicalError> {
        let scope = self
            .authorize(ctx, &ELECTION, actions::UPDATE, Some(id))
            .await?;
        let stored = self.find(&scope, id).await?;
        self.edit(&scope, &stored, patch, None).await
    }

    /// The same change made by a product administrator, whom the caller has authorized in
    /// `scope`: against `revision`, remembered by `key`.
    ///
    /// # Errors
    /// As [`Self::update`]; `Aborted` when the election has another revision.
    pub async fn update_as_product_admin(
        &self,
        scope: &AccessScope,
        id: Uuid,
        patch: ElectionPatch,
        revision: i64,
        key: Uuid,
    ) -> Result<Election, CanonicalError> {
        let stored = self.find(scope, id).await?;
        if stored.revision != revision {
            return Err(conflict());
        }
        self.edit(scope, &stored, patch, Some(key)).await
    }

    async fn edit(
        &self,
        scope: &AccessScope,
        stored: &Stored,
        patch: ElectionPatch,
        admin_edit: Option<Uuid>,
    ) -> Result<Election, CanonicalError> {
        let status = stored.election.status;
        let definition = match status {
            ElectionStatus::Draft => true,
            ElectionStatus::Scheduled | ElectionStatus::Open => {
                rules::require(frozen_fields(&patch))?;
                false
            }
            ElectionStatus::Closed | ElectionStatus::Released => {
                return Err(rules::wrong_status("change", status));
            }
        };
        let now = now();
        let ends_later = patch.closes_at.is_some();
        let election = apply(stored.election.clone(), patch, now);
        if !definition && ends_later && election.closes_at <= now {
            rules::accept(vec![Violation {
                field: "closes_at".to_owned(),
                description: "the new end must be in the future; close the election instead"
                    .to_owned(),
                reason: "WINDOW_PASSED",
            }])?;
        }
        self.check_definition(&election).await?;
        let mut change = Change::of(stored, election);
        change.definition = definition;
        change.admin_edit = admin_edit;
        self.save(scope, change).await
    }

    /// See [`vh_elections_sdk::ElectionsApi::delete_election`].
    ///
    /// # Errors
    /// `NotFound`, `FailedPrecondition`, `PermissionDenied`, `Aborted`, `Internal`.
    pub async fn delete(&self, ctx: &SecurityContext, id: Uuid) -> Result<(), CanonicalError> {
        let scope = self
            .authorize(ctx, &ELECTION, actions::DELETE, Some(id))
            .await?;
        let stored = self.find(&scope, id).await?;
        if stored.election.status != ElectionStatus::Draft {
            return Err(rules::wrong_status("delete", stored.election.status));
        }
        if stored.unit_held {
            // The row is the only trace of the unit.
            self.platform.return_unit(id).await?;
        }
        if self.store.delete(&scope, &stored).await? {
            self.leave_collection(&stored.election).await;
            Ok(())
        } else {
            Err(conflict())
        }
    }

    /// A lifecycle transition (`schedule`, `unschedule`, `open`, `close`, `release`).
    ///
    /// # Errors
    /// `NotFound`, `FailedPrecondition`, `ResourceExhausted`, `PermissionDenied`,
    /// `Aborted`, `Internal`.
    pub async fn transition(
        &self,
        ctx: &SecurityContext,
        id: Uuid,
        action: &'static str,
    ) -> Result<Election, CanonicalError> {
        let scope = self.authorize(ctx, &ELECTION, action, Some(id)).await?;
        let stored = self.find(&scope, id).await?;
        let now = now();
        match action {
            actions::SCHEDULE => self.schedule(&scope, stored, now).await,
            actions::UNSCHEDULE => self.unschedule(&scope, stored, now).await,
            actions::OPEN => self.open(&scope, stored, By::Manager, now).await,
            actions::CLOSE => self.close(&scope, stored, By::Manager, now).await,
            _ => self.release(ctx, &scope, stored, now).await,
        }
    }

    /// See [`vh_elections_sdk::ElectionsApi::get_eligibility`]: `get` for the count,
    /// and `list` as well when the members are asked.
    ///
    /// # Errors
    /// `InvalidArgument`, `NotFound`, `PermissionDenied`, `Internal`.
    pub async fn eligibility(
        &self,
        ctx: &SecurityContext,
        id: Uuid,
        query: EligibilityQuery,
    ) -> Result<Eligibility, CanonicalError> {
        let members = query.members == Some(true);
        let list = if members {
            Some(
                self.authorize(ctx, &ELIGIBILITY, actions::LIST, Some(id))
                    .await?,
            )
        } else {
            None
        };
        let scope = self
            .authorize(ctx, &ELIGIBILITY, actions::GET, Some(id))
            .await?;
        let after = query
            .cursor
            .as_deref()
            .map(|cursor| Uuid::parse_str(cursor).map_err(|_| invalid_cursor()))
            .transpose()?;
        let limit = query.limit.unwrap_or(DEFAULT_VOTERS).clamp(1, MAX_VOTERS);
        if let Some(list) = list {
            // Its own scope: a manager of one faculty may only observe the others.
            self.find(&list, id).await?;
        }
        let election = self.find(&scope, id).await?.election;

        let (eligible_count, mut voters) = if let Some(count) = election.eligible_count {
            let voters = if members {
                self.store.voters(&election, after, limit + 1).await?
            } else {
                Vec::new()
            };
            (count, voters)
        } else {
            let found = self
                .platform
                .eligible_voters(election.owner_tenant_id, &election.eligible_groups)
                .await?;
            let count = u64::try_from(found.len()).unwrap_or(u64::MAX);
            let wanted = if members { limit + 1 } else { 0 };
            let page = found
                .into_iter()
                .filter(|voter| after.is_none_or(|after| *voter > after))
                .take(usize::try_from(wanted).unwrap_or(usize::MAX))
                .collect();
            (count, page)
        };
        let limit = usize::try_from(limit).unwrap_or(usize::MAX);
        let next_cursor = if voters.len() > limit {
            voters.truncate(limit);
            voters.last().map(Uuid::to_string)
        } else {
            None
        };
        Ok(Eligibility {
            election_id: id,
            frozen: election.eligible_count.is_some(),
            eligible_count,
            voters,
            next_cursor,
        })
    }

    /// See [`vh_elections_sdk::ElectionsApi::my_elections`].
    ///
    /// # Errors
    /// `InvalidArgument`, `PermissionDenied`, `Internal`.
    pub async fn mine(
        &self,
        ctx: &SecurityContext,
        query: ListQuery,
    ) -> Result<VoterElectionPage, CanonicalError> {
        let scope = self
            .authorize(ctx, &ELECTION, actions::LIST_ELIGIBLE, None)
            .await?;
        Ok(self
            .store
            .list_eligible(&scope, ctx.subject_id(), &query)
            .await?)
    }

    /// See [`vh_elections_sdk::ElectionsApi::get_for_voting`].
    ///
    /// # Errors
    /// `NotFound`, `PermissionDenied`, `Internal`.
    pub async fn for_voting(
        &self,
        ctx: &SecurityContext,
        id: Uuid,
    ) -> Result<VotingView, CanonicalError> {
        let (election, eligible) = self.opened(ctx, id).await?;
        if !eligible {
            return Err(denied(NOT_ELIGIBLE));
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

    /// See [`vh_elections_sdk::ElectionsApi::is_in_snapshot`]. A caller asks about
    /// themself: who else may vote is for managers ([`Self::eligibility`]).
    ///
    /// # Errors
    /// `NotFound`, `PermissionDenied`, `Internal`.
    pub async fn in_snapshot(
        &self,
        ctx: &SecurityContext,
        id: Uuid,
        user_id: Uuid,
    ) -> Result<SnapshotMembership, CanonicalError> {
        let (_, eligible) = self.opened(ctx, id).await?;
        if user_id != ctx.subject_id() {
            return Err(denied(ACCESS_DENIED));
        }
        Ok(SnapshotMembership {
            election_id: id,
            user_id,
            eligible,
        })
    }

    /// An election that has opened, and whether the caller is in its snapshot. One that
    /// has not opened does not exist for voters.
    async fn opened(
        &self,
        ctx: &SecurityContext,
        id: Uuid,
    ) -> Result<(Election, bool), CanonicalError> {
        let scope = self
            .authorize(ctx, &ELECTION, actions::GET_ELIGIBLE, Some(id))
            .await?;
        let election = self.find(&scope, id).await?.election;
        if election.eligible_count.is_none() {
            return Err(not_found(id));
        }
        let eligible = self.store.is_eligible(&election, ctx.subject_id()).await?;
        Ok((election, eligible))
    }

    /// The election is gone. A membership that stays only keeps its collection from being
    /// deleted, so a failure is not the caller's.
    async fn leave_collection(&self, election: &Election) {
        let Some(collection) = election.collection_group_id else {
            return;
        };
        if let Err(err) = self
            .platform
            .leave_collection(collection, election.id)
            .await
        {
            tracing::warn!(election_id = %election.id, error = %err, "the election stays a member of its collection");
        }
    }

    async fn check_definition(&self, election: &Election) -> Result<(), CanonicalError> {
        let mut found = rules::shape(election, self.methods.as_ref());
        found.extend(self.unknown_groups(election).await?);
        rules::accept(found)
    }

    /// Groups and collection that are not the election's to use: a university election
    /// may use the groups of its faculties, not the other way round (VH-AUD-012).
    pub(super) async fn unknown_groups(
        &self,
        election: &Election,
    ) -> Result<Vec<Violation>, CanonicalError> {
        // Only what a draft can still change.
        if election.status != ElectionStatus::Draft {
            return Ok(Vec::new());
        }
        let tenant_id = election.owner_tenant_id;
        let mut found = Vec::new();
        for (n, group) in election.eligible_groups.iter().enumerate() {
            if !self
                .platform
                .has_user_group(tenant_id, group.group_id)
                .await?
            {
                found.push(Violation {
                    field: format!("eligible_groups[{n}].group_id"),
                    description: "not a user group of the election's organization".to_owned(),
                    reason: "UNKNOWN_GROUP",
                });
            }
        }
        if let Some(collection) = election.collection_group_id
            && !self.platform.has_collection(tenant_id, collection).await?
        {
            found.push(Violation {
                field: "collection_group_id".to_owned(),
                description: "not an election collection of the organization".to_owned(),
                reason: "UNKNOWN_COLLECTION",
            });
        }
        Ok(found)
    }
}

/// Now, as precise as the database keeps it.
fn now() -> DateTime<Utc> {
    Utc::now().trunc_subsecs(6)
}

/// The settings of a method without any are an empty object.
fn settings(config: Value) -> Value {
    if config.is_null() { json!({}) } else { config }
}

fn position(index: usize) -> u32 {
    u32::try_from(index).unwrap_or(u32::MAX)
}

/// Gives questions and options their ids and positions.
fn questions(new: Vec<NewQuestion>) -> Vec<Question> {
    new.into_iter()
        .enumerate()
        .map(|(index, question)| Question {
            id: Uuid::new_v4(),
            position: position(index),
            title: question.title.trim().to_owned(),
            description: question.description.trim().to_owned(),
            method_type: question.method_type,
            method_config: settings(question.method_config),
            required: question.required,
            options: question
                .options
                .into_iter()
                .enumerate()
                .map(|(index, option)| ElectionOption {
                    id: Uuid::new_v4(),
                    position: position(index),
                    label: option.label.trim().to_owned(),
                })
                .collect(),
        })
        .collect()
}

/// The fields of a patch that are frozen once an election is scheduled (VH-ELE-004).
fn frozen_fields(patch: &ElectionPatch) -> Vec<Violation> {
    [
        ("kind", patch.kind.is_some()),
        ("secrecy", patch.secrecy.is_some()),
        ("opens_at", patch.opens_at.is_some()),
        ("quorum", patch.quorum.is_some()),
        ("results_visibility", patch.results_visibility.is_some()),
        ("eligible_groups", patch.eligible_groups.is_some()),
        ("questions", patch.questions.is_some()),
    ]
    .into_iter()
    .filter(|(_, changed)| *changed)
    .map(|(field, _)| Violation {
        field: field.to_owned(),
        description: "can be changed in a draft only".to_owned(),
        reason: "FROZEN",
    })
    .collect()
}

fn apply(mut election: Election, patch: ElectionPatch, now: DateTime<Utc>) -> Election {
    if let Some(title) = patch.title {
        title.trim().clone_into(&mut election.title);
    }
    if let Some(description) = patch.description {
        election.description = description;
    }
    if let Some(kind) = patch.kind {
        election.kind = kind;
    }
    if let Some(secrecy) = patch.secrecy {
        election.secrecy = secrecy;
    }
    if let Some(opens_at) = patch.opens_at {
        election.opens_at = opens_at.trunc_subsecs(6);
    }
    if let Some(closes_at) = patch.closes_at {
        election.closes_at = closes_at.trunc_subsecs(6);
    }
    if let Some(quorum) = patch.quorum {
        election.quorum = quorum;
    }
    if let Some(visibility) = patch.results_visibility {
        election.results_visibility = visibility;
    }
    if let Some(groups) = patch.eligible_groups {
        election.eligible_groups = groups;
    }
    if let Some(new) = patch.questions {
        election.questions = questions(new);
    }
    election.updated_at = now;
    election
}

fn denied(reason: &str) -> CanonicalError {
    ElectionResourceError::permission_denied()
        .with_reason(reason)
        .create()
}

fn not_found(id: Uuid) -> CanonicalError {
    ElectionResourceError::not_found("election not found")
        .with_resource(id.to_string())
        .create()
}

/// The election changed between the read and the write.
pub(super) fn conflict() -> CanonicalError {
    ElectionResourceError::aborted("the election was changed by someone else; load it again")
        .with_reason("CONCURRENT_CHANGE")
        .create()
}

fn invalid_cursor() -> CanonicalError {
    ElectionResourceError::invalid_argument()
        .with_field_violation("cursor", "not a cursor of this list", "INVALID_CURSOR")
        .create()
}

#[cfg(test)]
#[path = "service_tests.rs"]
mod service_tests;
