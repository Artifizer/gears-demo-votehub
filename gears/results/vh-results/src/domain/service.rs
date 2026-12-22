//! The Results Engine service: what callers read (DESIGN §7.3).
//!
//! Every method first asks the PDP (docs/arch/authorization.md §4) and works on the rows
//! the returned scope permits. Staff read results at any stage with `get_unreleased`.
//! Everyone else reads with `get`, after the release or while a `live` election is open,
//! and only when Election Manager shows them the election: its voters and the auditors.

use std::collections::BTreeMap;
use std::sync::Arc;

use authz_resolver_sdk::{PolicyEnforcer, ResourceType};
use chrono::{Days, NaiveDate, NaiveTime, Utc};
use toolkit_canonical_errors::CanonicalError;
use toolkit_macros::domain_model;
use toolkit_security::{AccessScope, SecurityContext};
use uuid::Uuid;
use vh_elections_sdk::models::{ElectionStatus, ResultsVisibility, Secrecy};
use vh_gear_support::pep::{ACCESS_DENIED, COLLECTED_PROPERTIES};
use vh_results_sdk::gts::{EXPORT_TYPE, OVERVIEW_TYPE, RESULT_TYPE, TURNOUT_TYPE, actions};
use vh_results_sdk::models::{
    BallotDay, ElectionResults, Export, ExportFormat, LiveState, NewExport, Overview, PageQuery,
    QuestionTally, Reconciliation, ReconciliationStatus, ResultsStage, Turnout, TurnoutPage,
};
use vh_results_sdk::{
    ExportResourceError, OverviewResourceError, ResultResourceError, TurnoutResourceError,
};

use super::ports::{Elections, Figures, Phase, ResultsStore};

/// Days the overview looks back.
const DAYS: u64 = 30;

/// PEP descriptor of turnout and live state.
pub const TURNOUT: ResourceType = ResourceType::from_static(TURNOUT_TYPE, COLLECTED_PROPERTIES);
/// PEP descriptor of results.
pub const RESULT: ResourceType = ResourceType::from_static(RESULT_TYPE, COLLECTED_PROPERTIES);
/// PEP descriptor of the overview.
pub const OVERVIEW: ResourceType = ResourceType::from_static(OVERVIEW_TYPE, COLLECTED_PROPERTIES);
/// PEP descriptor of an export.
pub const EXPORT: ResourceType = ResourceType::from_static(EXPORT_TYPE, COLLECTED_PROPERTIES);

/// Reason of a refusal to a voter before the release.
const NOT_RELEASED: &str = "NOT_RELEASED";
/// Items per page when the caller names no limit.
const DEFAULT_PAGE: u64 = 100;
const MAX_PAGE: u64 = 1000;

/// Results Engine operations behind [`vh_results_sdk::ResultsApi`].
#[domain_model]
pub struct ResultsService {
    enforcer: PolicyEnforcer,
    store: Arc<dyn ResultsStore>,
    elections: Arc<dyn Elections>,
    min_secret_ballots: u64,
}

impl ResultsService {
    /// A service that asks `enforcer` before every operation. The tallies of a secret
    /// election with fewer than `min_secret_ballots` ballots are never shown.
    #[must_use]
    pub fn new(
        enforcer: PolicyEnforcer,
        store: Arc<dyn ResultsStore>,
        elections: Arc<dyn Elections>,
        min_secret_ballots: u64,
    ) -> Self {
        Self {
            enforcer,
            store,
            elections,
            min_secret_ballots,
        }
    }

    async fn authorize(
        &self,
        ctx: &SecurityContext,
        resource: &ResourceType,
        action: &str,
        id: Option<Uuid>,
        denied: fn() -> CanonicalError,
    ) -> Result<AccessScope, CanonicalError> {
        vh_gear_support::authorize(&self.enforcer, ctx, resource, action, id, denied).await
    }

    async fn followed(&self, ctx: &SecurityContext, id: Uuid) -> Result<Figures, CanonicalError> {
        let scope = self
            .authorize(ctx, &TURNOUT, actions::GET, Some(id), turnout_denied)
            .await?;
        self.store.find(&scope, id).await?.ok_or_else(|| {
            TurnoutResourceError::not_found("no such election has opened")
                .with_resource(id.to_string())
                .create()
        })
    }

    /// See [`vh_results_sdk::ResultsApi::get_live_state`].
    ///
    /// # Errors
    /// `NotFound`, `PermissionDenied`, `Internal`.
    pub async fn live_state(
        &self,
        ctx: &SecurityContext,
        election_id: Uuid,
    ) -> Result<LiveState, CanonicalError> {
        let figures = self.followed(ctx, election_id).await?;
        Ok(LiveState {
            election_id,
            seq: figures.seq,
            turnout: turnout(&figures),
            history: self.store.history(&figures).await?,
            tallies: self.tallies(&figures).0,
        })
    }

    /// See [`vh_results_sdk::ResultsApi::get_turnout`].
    ///
    /// # Errors
    /// `NotFound`, `PermissionDenied`, `Internal`.
    pub async fn turnout(
        &self,
        ctx: &SecurityContext,
        election_id: Uuid,
    ) -> Result<Turnout, CanonicalError> {
        Ok(turnout(&self.followed(ctx, election_id).await?))
    }

    /// See [`vh_results_sdk::ResultsApi::list_turnout`].
    ///
    /// # Errors
    /// `InvalidArgument`, `PermissionDenied`, `Internal`.
    pub async fn turnouts(
        &self,
        ctx: &SecurityContext,
        query: PageQuery,
    ) -> Result<TurnoutPage, CanonicalError> {
        let scope = self
            .authorize(ctx, &TURNOUT, actions::GET, None, turnout_denied)
            .await?;
        let after = query
            .cursor
            .map(|cursor| cursor.parse::<Uuid>())
            .transpose()
            .map_err(|_| {
                TurnoutResourceError::invalid_argument()
                    .with_field_violation("cursor", "not a cursor of this list", "INVALID_CURSOR")
                    .create()
            })?;
        let limit = query.limit.unwrap_or(DEFAULT_PAGE).clamp(1, MAX_PAGE);
        let mut found = self.store.page(&scope, after, limit + 1).await?;
        let size = usize::try_from(limit).unwrap_or(usize::MAX);
        let next_cursor = (found.len() > size).then(|| {
            found.truncate(size);
            found.last().map(|figures| figures.election_id.to_string())
        });
        Ok(TurnoutPage {
            items: found.iter().map(turnout).collect(),
            next_cursor: next_cursor.flatten(),
        })
    }

    /// See [`vh_results_sdk::ResultsApi::get_results`].
    ///
    /// # Errors
    /// `NotFound`, `PermissionDenied`, `Internal`.
    pub async fn results(
        &self,
        ctx: &SecurityContext,
        election_id: Uuid,
    ) -> Result<ElectionResults, CanonicalError> {
        let id = Some(election_id);
        let staff = self
            .authorize(ctx, &RESULT, actions::GET_UNRELEASED, id, result_denied)
            .await;
        match staff {
            // A manager may be a voter of an election elsewhere: go on as one.
            Ok(scope) => {
                if let Some(figures) = self.store.find(&scope, election_id).await? {
                    let mut results = self.view(&figures);
                    results.reconciliation = reconciliation(&figures);
                    return Ok(results);
                }
            }
            Err(CanonicalError::PermissionDenied { .. }) => {}
            Err(err) => return Err(err),
        }
        let scope = self
            .authorize(ctx, &RESULT, actions::GET, id, result_denied)
            .await?;
        let election = self.elections.visible(ctx, election_id).await?;
        let mut figures = self
            .store
            .find(&scope, election_id)
            .await?
            .ok_or_else(|| not_found(election_id))?;
        let is_released = election.status == ElectionStatus::Released && is_matched(&figures);
        let is_live = election.visibility == ResultsVisibility::Live
            && election.secrecy == Secrecy::Open
            && election.status == ElectionStatus::Open;
        if is_released {
            // The event of the release may still be on its way.
            figures.phase = Phase::Released;
        } else if !is_live {
            return Err(ResultResourceError::permission_denied()
                .with_reason(NOT_RELEASED)
                .create());
        }
        Ok(self.view(&figures))
    }

    /// See [`vh_results_sdk::ResultsApi::get_overview`].
    ///
    /// # Errors
    /// `PermissionDenied`, `Internal`.
    pub async fn overview(&self, ctx: &SecurityContext) -> Result<Overview, CanonicalError> {
        let scope = self
            .authorize(ctx, &OVERVIEW, actions::GET, None, || {
                OverviewResourceError::permission_denied()
                    .with_reason(ACCESS_DENIED)
                    .create()
            })
            .await?;
        let totals = self.store.totals(&scope).await?;
        Ok(Overview {
            open_elections: totals.open,
            scheduled_elections: self.elections.scheduled(ctx).await?,
            awaiting_release: totals.closed,
            ballots_cast: totals.ballots,
            ballots_per_day: self.last_days(&scope, Utc::now().date_naive()).await?,
        })
    }

    /// The ballots of the [`DAYS`] days up to `today`, with those nobody voted on.
    async fn last_days(
        &self,
        scope: &AccessScope,
        today: NaiveDate,
    ) -> Result<Vec<BallotDay>, CanonicalError> {
        let first = today - Days::new(DAYS - 1);
        let since = first.and_time(NaiveTime::MIN).and_utc();
        let found: BTreeMap<NaiveDate, u64> = self
            .store
            .ballots_per_day(scope, since)
            .await?
            .into_iter()
            .collect();
        Ok(first
            .iter_days()
            .take_while(|day| *day <= today)
            .map(|day| BallotDay {
                day,
                ballots: found.get(&day).copied().unwrap_or_default(),
            })
            .collect())
    }

    /// See [`vh_results_sdk::ResultsApi::create_export`].
    ///
    /// # Errors
    /// `NotFound`, `FailedPrecondition` before the release, `PermissionDenied`, `Internal`.
    pub async fn export(
        &self,
        ctx: &SecurityContext,
        election_id: Uuid,
        export: NewExport,
    ) -> Result<Export, CanonicalError> {
        let scope = self
            .authorize(ctx, &EXPORT, actions::CREATE, Some(election_id), || {
                ExportResourceError::permission_denied()
                    .with_reason(ACCESS_DENIED)
                    .create()
            })
            .await?;
        let missing = || {
            ExportResourceError::not_found("no such election has opened")
                .with_resource(election_id.to_string())
                .create()
        };
        let mut figures = self
            .store
            .find(&scope, election_id)
            .await?
            .ok_or_else(missing)?;
        let election = self.elections.get(election_id).await?.ok_or_else(missing)?;
        if election.status != ElectionStatus::Released || !is_matched(&figures) {
            return Err(ExportResourceError::failed_precondition()
                .with_precondition_violation(
                    election_id.to_string(),
                    "only released results can be exported",
                    NOT_RELEASED,
                )
                .create());
        }
        // The event of the release may still be on its way.
        figures.phase = Phase::Released;
        figures.released_at = figures.released_at.or(election.released_at);
        // The same view as on screen, so a tally that is held back stays so (VH-ANO-013).
        let results = self.view(&figures);
        let content = match export.format {
            ExportFormat::Csv => super::export::csv(&election, &results),
        };
        Ok(Export {
            election_id,
            format: export.format,
            file_name: format!("results-{election_id}.csv"),
            content,
            created_at: Utc::now(),
        })
    }

    /// The tallies anyone may see now, and whether they are held back for good.
    fn tallies(&self, figures: &Figures) -> (Vec<QuestionTally>, bool) {
        if figures.secret {
            if !is_matched(figures) {
                return (Vec::new(), false);
            }
            // With so few ballots a tally tells who chose what (VH-ANO-013).
            if (1..self.min_secret_ballots).contains(&figures.participated) {
                return (Vec::new(), true);
            }
        }
        let tallies = figures.tallies.iter().map(|tally| QuestionTally {
            question_id: tally.question_id,
            method_type: tally.method_type.clone(),
            outcome: tally.outcome.clone(),
        });
        (tallies.collect(), false)
    }

    fn view(&self, figures: &Figures) -> ElectionResults {
        let (questions, suppressed) = self.tallies(figures);
        ElectionResults {
            election_id: figures.election_id,
            stage: match (figures.phase, is_matched(figures)) {
                (Phase::Released, true) => ResultsStage::Released,
                (Phase::Closed, true) => ResultsStage::Reconciled,
                _ => ResultsStage::Provisional,
            },
            quorum_met: figures.participated >= figures.quorum_votes,
            turnout: turnout(figures),
            questions,
            suppressed,
            reconciliation: None,
            released_at: figures.released_at,
        }
    }
}

fn is_matched(figures: &Figures) -> bool {
    figures.reconciled.is_some_and(|totals| totals.matched)
}

fn reconciliation(figures: &Figures) -> Option<Reconciliation> {
    if figures.phase == Phase::Open {
        return None;
    }
    let Some(totals) = figures.reconciled else {
        return Some(Reconciliation {
            status: ReconciliationStatus::Pending,
            participations: 0,
            ballots: 0,
            counted: 0,
            reconciled_at: None,
        });
    };
    Some(Reconciliation {
        status: if totals.matched {
            ReconciliationStatus::Matched
        } else {
            ReconciliationStatus::Mismatched
        },
        participations: totals.participations,
        ballots: totals.ballots,
        counted: totals.counted,
        reconciled_at: Some(totals.at),
    })
}

#[allow(
    clippy::cast_precision_loss,
    reason = "numbers of voters stay far below 2^52"
)]
fn turnout(figures: &Figures) -> Turnout {
    let percent = if figures.eligible == 0 {
        0.0
    } else {
        figures.participated as f64 / figures.eligible as f64 * 100.0
    };
    Turnout {
        election_id: figures.election_id,
        eligible: figures.eligible,
        participated: figures.participated,
        percent,
        updated_at: figures.updated_at,
    }
}

fn turnout_denied() -> CanonicalError {
    TurnoutResourceError::permission_denied()
        .with_reason(ACCESS_DENIED)
        .create()
}

fn result_denied() -> CanonicalError {
    ResultResourceError::permission_denied()
        .with_reason(ACCESS_DENIED)
        .create()
}

fn not_found(id: Uuid) -> CanonicalError {
    ResultResourceError::not_found("no such election has opened")
        .with_resource(id.to_string())
        .create()
}

#[cfg(test)]
#[path = "service_tests.rs"]
mod service_tests;
