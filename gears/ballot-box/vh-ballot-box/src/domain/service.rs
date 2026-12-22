//! The Ballot Box service.
//!
//! Election Manager answers first, in the caller's name: whether the election exists for
//! them, whether they are in its snapshot, and which tenant it belongs to. Then the PDP is
//! asked about that tenant (docs/arch/authorization.md §4), and rows are read and written
//! with the scope it returns. Choices are never logged, nor named in an error.

use std::sync::Arc;

use authz_resolver_sdk::{PolicyEnforcer, ResourceType};
use chrono::{NaiveDate, SubsecRound, Utc};
use toolkit_canonical_errors::CanonicalError;
use toolkit_macros::domain_model;
use toolkit_security::{AccessScope, SecurityContext};
use uuid::Uuid;
use vh_ballot_box_sdk::gts::{
    BALLOT_FORM_TYPE, BALLOT_TYPE, PARTICIPATION_TYPE, SEALED_BALLOT_TYPE, actions,
};
use vh_ballot_box_sdk::models::{
    BallotCounts, BallotForm, BallotReceipt, FormOption, FormQuestion, NewBallot, PageQuery,
    Participation, ParticipationPage, SealedBallotPage,
};
use vh_ballot_box_sdk::{
    BallotFormResourceError, BallotResourceError, ParticipationResourceError,
    SealedBallotResourceError,
};
use vh_elections_sdk::models::{Election, ElectionStatus, Question, Secrecy};
use vh_gear_support::pep::{ACCESS_DENIED, RESOURCE_PROPERTIES};

use super::ports::{Ballot, BallotStore, CastError, Elections, Methods, Voted};
use super::rules;

/// PEP descriptor of a ballot.
pub const BALLOT: ResourceType = ResourceType::from_static(BALLOT_TYPE, RESOURCE_PROPERTIES);
/// PEP descriptor of a ballot form.
pub const BALLOT_FORM: ResourceType =
    ResourceType::from_static(BALLOT_FORM_TYPE, RESOURCE_PROPERTIES);
/// PEP descriptor of a participation record.
pub const PARTICIPATION: ResourceType =
    ResourceType::from_static(PARTICIPATION_TYPE, RESOURCE_PROPERTIES);
/// PEP descriptor of sealed ballots.
pub const SEALED_BALLOT: ResourceType =
    ResourceType::from_static(SEALED_BALLOT_TYPE, RESOURCE_PROPERTIES);

/// Items per page when the caller names no limit.
const DEFAULT_PAGE: u64 = 100;
const MAX_PAGE: u64 = 1000;

/// Ballot Box operations behind [`vh_ballot_box_sdk::BallotBoxApi`].
#[domain_model]
pub struct BallotService {
    enforcer: PolicyEnforcer,
    store: Arc<dyn BallotStore>,
    elections: Arc<dyn Elections>,
    methods: Arc<dyn Methods>,
}

impl BallotService {
    /// A service that asks `enforcer` before every operation.
    #[must_use]
    pub fn new(
        enforcer: PolicyEnforcer,
        store: Arc<dyn BallotStore>,
        elections: Arc<dyn Elections>,
        methods: Arc<dyn Methods>,
    ) -> Self {
        Self {
            enforcer,
            store,
            elections,
            methods,
        }
    }

    async fn authorize_in(
        &self,
        ctx: &SecurityContext,
        resource: &ResourceType,
        action: &str,
        tenant_id: Uuid,
        denied: fn() -> CanonicalError,
    ) -> Result<AccessScope, CanonicalError> {
        vh_gear_support::pep::authorize_in_tenant(
            &self.enforcer,
            ctx,
            resource,
            action,
            tenant_id,
            denied,
        )
        .await
    }

    /// See [`vh_ballot_box_sdk::BallotBoxApi::get_ballot_form`].
    ///
    /// # Errors
    /// `NotFound`, `PermissionDenied`, `Internal`.
    pub async fn form(
        &self,
        ctx: &SecurityContext,
        election_id: Uuid,
    ) -> Result<BallotForm, CanonicalError> {
        let election = self.elections.for_voting(ctx, election_id).await?;
        let scope = self
            .authorize_in(
                ctx,
                &BALLOT_FORM,
                actions::GET,
                election.owner_tenant_id,
                || {
                    BallotFormResourceError::permission_denied()
                        .with_reason(ACCESS_DENIED)
                        .create()
                },
            )
            .await?;
        let voter_id = ctx.subject_id();
        let secret = election.secrecy == Secrecy::Secret;
        let voted = self
            .store
            .participation(&scope, election_id, voter_id)
            .await?;
        let own_choices = if voted.is_some() && !secret {
            self.store
                .open_choices(&scope, election_id, voter_id)
                .await?
        } else {
            None
        };
        let voter_limit_reached = match election.voter_limit {
            Some(limit) => self.store.accepted(&scope, election_id).await? >= u64::from(limit),
            None => false,
        };
        Ok(BallotForm {
            election_id,
            questions: self.questions(election.questions)?,
            title: election.title,
            description: election.description,
            owner_tenant_id: election.owner_tenant_id,
            kind: election.kind,
            status: election.status,
            secret,
            results_visibility: election.results_visibility,
            opens_at: election.opens_at,
            closes_at: election.closes_at,
            voter_limit_reached,
            participation: voted.as_ref().map(participation),
            own_choices,
        })
    }

    fn questions(&self, questions: Vec<Question>) -> Result<Vec<FormQuestion>, CanonicalError> {
        questions
            .into_iter()
            .map(|question| {
                let ballot_schema = self
                    .methods
                    .ballot_schema(&question.method_type)
                    .ok_or_else(|| rules::no_method(&question.method_type))?;
                Ok(FormQuestion {
                    id: question.id,
                    title: question.title,
                    description: question.description,
                    method_type: question.method_type,
                    method_config: question.method_config,
                    ballot_schema,
                    required: question.required,
                    options: question
                        .options
                        .into_iter()
                        .map(|option| FormOption {
                            id: option.id,
                            label: option.label,
                        })
                        .collect(),
                })
            })
            .collect()
    }

    /// See [`vh_ballot_box_sdk::BallotBoxApi::cast_ballot`].
    ///
    /// # Errors
    /// `InvalidArgument`, `AlreadyExists`, `FailedPrecondition`, `ResourceExhausted`,
    /// `NotFound`, `PermissionDenied`, `Internal`.
    pub async fn cast(
        &self,
        ctx: &SecurityContext,
        election_id: Uuid,
        ballot: NewBallot,
    ) -> Result<BallotReceipt, CanonicalError> {
        let election = self.elections.for_voting(ctx, election_id).await?;
        let scope = self
            .authorize_in(
                ctx,
                &BALLOT,
                actions::CAST,
                election.owner_tenant_id,
                || {
                    BallotResourceError::permission_denied()
                        .with_reason(ACCESS_DENIED)
                        .create()
                },
            )
            .await?;
        // As precise as the database keeps it.
        let cast_at = Utc::now().trunc_subsecs(6);
        if !rules::is_open(&election, cast_at) {
            return Err(BallotResourceError::failed_precondition()
                .with_precondition_violation(
                    "election",
                    "the election does not accept ballots now",
                    "VOTING_CLOSED",
                )
                .create());
        }
        let found = rules::check(&election.questions, &ballot.choices, self.methods.as_ref())?;
        if let Some(err) = refused(found) {
            return Err(err);
        }
        let participation_id = Uuid::new_v4();
        let stored = self
            .store
            .cast(
                &scope,
                Ballot {
                    election_id,
                    owner_tenant_id: election.owner_tenant_id,
                    secret: election.secrecy == Secrecy::Secret,
                    voter_limit: election.voter_limit,
                    participation_id,
                    voter_id: ctx.subject_id(),
                    choices: ballot.choices,
                    cast_at,
                },
            )
            .await;
        match stored {
            Ok(()) => Ok(BallotReceipt {
                election_id,
                receipt: rules::receipt(participation_id),
                cast_at,
            }),
            Err(CastError::AlreadyVoted) => Err(BallotResourceError::already_exists(
                "you have already voted in this election",
            )
            .with_resource(election_id.to_string())
            .create()),
            Err(CastError::LimitReached) => Err(BallotResourceError::resource_exhausted(
                "the election has reached its voter limit",
            )
            .with_quota_violation(
                "voters_per_election",
                "the plan allows no more voters in this election",
            )
            .create()),
            Err(CastError::Store(err)) => Err(err.into()),
        }
    }

    /// See [`vh_ballot_box_sdk::BallotBoxApi::my_participations`].
    ///
    /// # Errors
    /// `InvalidArgument`, `PermissionDenied`, `Internal`.
    pub async fn participations(
        &self,
        ctx: &SecurityContext,
        query: PageQuery,
    ) -> Result<ParticipationPage, CanonicalError> {
        let scope = vh_gear_support::authorize(
            &self.enforcer,
            ctx,
            &PARTICIPATION,
            actions::LIST,
            None,
            || {
                ParticipationResourceError::permission_denied()
                    .with_reason(ACCESS_DENIED)
                    .create()
            },
        )
        .await?;
        let after = match query.cursor.as_deref() {
            Some(cursor) => Some(day_and_id(cursor).ok_or_else(|| {
                ParticipationResourceError::invalid_argument()
                    .with_field_violation("cursor", "not a cursor of this list", "INVALID_CURSOR")
                    .create()
            })?),
            None => None,
        };
        let limit = page_size(query.limit);
        let mut rows = self
            .store
            .participations(&scope, ctx.subject_id(), after, limit + 1)
            .await?;
        let next_cursor = cut(&mut rows, limit).map(|last| format!("{}~{}", last.cast_on, last.id));
        Ok(ParticipationPage {
            items: rows.iter().map(participation).collect(),
            next_cursor,
        })
    }

    /// The election and the scope of its stored ballots.
    async fn counted(
        &self,
        ctx: &SecurityContext,
        action: &str,
        election_id: Uuid,
    ) -> Result<(Election, AccessScope), CanonicalError> {
        let election = self.elections.get(ctx, election_id).await?;
        let scope = self
            .authorize_in(
                ctx,
                &SEALED_BALLOT,
                action,
                election.owner_tenant_id,
                || {
                    SealedBallotResourceError::permission_denied()
                        .with_reason(ACCESS_DENIED)
                        .create()
                },
            )
            .await?;
        Ok((election, scope))
    }

    /// See [`vh_ballot_box_sdk::BallotBoxApi::count_ballots`].
    ///
    /// # Errors
    /// `NotFound`, `PermissionDenied`, `Internal`.
    pub async fn counts(
        &self,
        ctx: &SecurityContext,
        election_id: Uuid,
    ) -> Result<BallotCounts, CanonicalError> {
        let (election, scope) = self.counted(ctx, actions::COUNT, election_id).await?;
        let counts = self
            .store
            .count(&scope, election_id, election.secrecy == Secrecy::Secret)
            .await?;
        Ok(BallotCounts {
            election_id,
            participations: counts.participations,
            sealed_ballots: counts.ballots,
        })
    }

    /// See [`vh_ballot_box_sdk::BallotBoxApi::list_sealed_ballots`].
    ///
    /// # Errors
    /// `NotFound`, `FailedPrecondition`, `InvalidArgument`, `PermissionDenied`,
    /// `Internal`.
    pub async fn sealed(
        &self,
        ctx: &SecurityContext,
        election_id: Uuid,
        query: PageQuery,
    ) -> Result<SealedBallotPage, CanonicalError> {
        let (election, scope) = self.counted(ctx, actions::LIST, election_id).await?;
        let secret = election.secrecy == Secrecy::Secret;
        let is_over = matches!(
            election.status,
            ElectionStatus::Closed | ElectionStatus::Released
        );
        if secret && !is_over {
            return Err(SealedBallotResourceError::failed_precondition()
                .with_precondition_violation(
                    "election",
                    "secret ballots can be read once the election is closed",
                    "VOTING_NOT_CLOSED",
                )
                .create());
        }
        let after = match query.cursor.as_deref() {
            Some(cursor) => Some(cursor.parse::<Uuid>().map_err(|_| {
                SealedBallotResourceError::invalid_argument()
                    .with_field_violation("cursor", "not a cursor of this list", "INVALID_CURSOR")
                    .create()
            })?),
            None => None,
        };
        let limit = page_size(query.limit);
        let mut items = self
            .store
            .ballots(&scope, election_id, secret, after, limit + 1)
            .await?;
        let next_cursor = cut(&mut items, limit).map(|last| last.id.to_string());
        Ok(SealedBallotPage { items, next_cursor })
    }
}

fn participation(voted: &Voted) -> Participation {
    Participation {
        election_id: voted.election_id,
        receipt: rules::receipt(voted.id),
        cast_on: voted.cast_on,
        cast_at: voted.cast_at,
    }
}

fn page_size(limit: Option<u64>) -> u64 {
    limit.unwrap_or(DEFAULT_PAGE).clamp(1, MAX_PAGE)
}

/// Cuts the row read beyond the page; returns the page's last row when there was one.
fn cut<T>(rows: &mut Vec<T>, limit: u64) -> Option<&T> {
    let limit = usize::try_from(limit).unwrap_or(usize::MAX);
    if rows.len() <= limit {
        return None;
    }
    rows.truncate(limit);
    rows.last()
}

fn day_and_id(cursor: &str) -> Option<(NaiveDate, Uuid)> {
    let (day, id) = cursor.split_once('~')?;
    Some((day.parse().ok()?, id.parse().ok()?))
}

fn refused(found: Vec<rules::Violation>) -> Option<CanonicalError> {
    let mut found = found.into_iter();
    let first = found.next()?;
    let mut err = BallotResourceError::invalid_argument().with_field_violation(
        first.field,
        first.description,
        first.reason,
    );
    for violation in found {
        err = err.with_field_violation(violation.field, violation.description, violation.reason);
    }
    Some(err.create())
}

#[cfg(test)]
#[path = "service_tests.rs"]
mod service_tests;
