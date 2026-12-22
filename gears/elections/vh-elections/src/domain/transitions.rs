//! The state machine of an election (DESIGN §7.1), started by a manager or by the
//! scheduler.

use chrono::{DateTime, Utc};
use toolkit_canonical_errors::CanonicalError;
use toolkit_macros::domain_model;
use toolkit_security::{AccessScope, SecurityContext};
use uuid::Uuid;
use vh_elections_sdk::ElectionResourceError;
use vh_elections_sdk::models::{Election, ElectionStatus, Secrecy};

use super::ports::{Change, Notice, Outcome, Stored};
use super::rules;
use super::scheduler::is_active;
use super::service::{ElectionService, conflict};

/// Who starts a transition.
#[domain_model]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum By {
    /// A manager, now: the voting window moves to the present.
    Manager,
    /// The clock, at the time the election names.
    Clock,
}

impl Change {
    /// A change of `stored` to `election` that leaves the rest as it is.
    pub(super) fn of(stored: &Stored, election: Election) -> Self {
        Self {
            election,
            revision: stored.revision,
            unit_held: stored.unit_held,
            definition: false,
            snapshot: None,
            notices: Vec::new(),
            admin_edit: None,
        }
    }
}

impl ElectionService {
    /// Draft → scheduled.
    pub(super) async fn schedule(
        &self,
        scope: &AccessScope,
        stored: Stored,
        now: DateTime<Utc>,
    ) -> Result<Election, CanonicalError> {
        if stored.election.status != ElectionStatus::Draft {
            return Err(rules::wrong_status("schedule", stored.election.status));
        }
        self.check_ready(&stored.election, now).await?;
        let stored = self.take_unit(scope, stored, now).await?;
        let mut election = stored.election.clone();
        election.status = ElectionStatus::Scheduled;
        election.updated_at = now;
        let mut change = Change::of(&stored, election);
        change.notices.push(Notice::Scheduled);
        self.start(scope, change).await
    }

    /// Scheduled → draft.
    pub(super) async fn unschedule(
        &self,
        scope: &AccessScope,
        stored: Stored,
        now: DateTime<Utc>,
    ) -> Result<Election, CanonicalError> {
        if stored.election.status != ElectionStatus::Scheduled {
            return Err(rules::wrong_status("unschedule", stored.election.status));
        }
        let mut election = stored.election.clone();
        election.status = ElectionStatus::Draft;
        election.voter_limit = None;
        election.updated_at = now;
        let mut change = Change::of(&stored, election);
        change.notices.push(Notice::Unscheduled);
        self.finish(scope, change).await
    }

    /// Draft or scheduled → open: freezes the eligible voters and invites them.
    pub(super) async fn open(
        &self,
        scope: &AccessScope,
        mut stored: Stored,
        by: By,
        now: DateTime<Utc>,
    ) -> Result<Election, CanonicalError> {
        match stored.election.status {
            ElectionStatus::Draft | ElectionStatus::Scheduled => {}
            status => return Err(rules::wrong_status("open", status)),
        }
        if by == By::Manager {
            self.check_ready(&stored.election, now).await?;
        }
        let voters = self
            .platform
            .eligible_voters(
                stored.election.owner_tenant_id,
                &stored.election.eligible_groups,
            )
            .await?;
        if by == By::Manager && voters.is_empty() {
            return Err(ElectionResourceError::failed_precondition()
                .with_precondition_violation(
                    "eligible_groups",
                    "nobody in the chosen groups may vote",
                    "NO_ELIGIBLE_VOTERS",
                )
                .create());
        }
        if stored.election.status == ElectionStatus::Draft {
            stored = self.take_unit(scope, stored, now).await?;
        }
        let mut election = stored.election.clone();
        election.status = ElectionStatus::Open;
        election.eligible_count = Some(u64::try_from(voters.len()).unwrap_or(u64::MAX));
        election.updated_at = now;
        if by == By::Manager {
            election.opens_at = now;
        }
        let mut change = Change::of(&stored, election);
        change.notices = std::iter::once(Notice::Opened)
            .chain(voters.iter().copied().map(Notice::Invited))
            .collect();
        change.snapshot = Some(voters);
        self.start(scope, change).await
    }

    /// Open → closed.
    pub(super) async fn close(
        &self,
        scope: &AccessScope,
        stored: Stored,
        by: By,
        now: DateTime<Utc>,
    ) -> Result<Election, CanonicalError> {
        if stored.election.status != ElectionStatus::Open {
            return Err(rules::wrong_status("close", stored.election.status));
        }
        let mut election = stored.election.clone();
        election.status = ElectionStatus::Closed;
        election.updated_at = now;
        if by == By::Manager {
            election.closes_at = now.max(election.opens_at);
        }
        let mut change = Change::of(&stored, election);
        change.notices.push(Notice::Closed);
        self.finish(scope, change).await
    }

    /// Closed → released, once Results Engine has counted every ballot (VH-RES-012).
    pub(super) async fn release(
        &self,
        ctx: &SecurityContext,
        scope: &AccessScope,
        stored: Stored,
        now: DateTime<Utc>,
    ) -> Result<Election, CanonicalError> {
        if stored.election.status != ElectionStatus::Closed {
            return Err(rules::wrong_status("release", stored.election.status));
        }
        let refused = |description: &str, reason: &str| {
            ElectionResourceError::failed_precondition()
                .with_precondition_violation("results", description, reason)
                .create()
        };
        let totals = match self.results.outcome(ctx, stored.election.id).await? {
            Outcome::Matched(totals) => totals,
            Outcome::Pending => {
                return Err(refused(
                    "the ballots are still being counted",
                    "NOT_RECONCILED",
                ));
            }
            Outcome::Mismatched => {
                return Err(refused(
                    "the counted ballots do not match the accepted ones",
                    "RESULTS_MISMATCH",
                ));
            }
        };
        let mut election = stored.election.clone();
        election.status = ElectionStatus::Released;
        election.released_at = Some(now);
        election.released_by = Some(ctx.subject_id());
        election.updated_at = now;
        let mut change = Change::of(&stored, election);
        change.notices.push(Notice::Released(totals));
        self.save(scope, change).await
    }

    async fn check_ready(
        &self,
        election: &Election,
        now: DateTime<Utc>,
    ) -> Result<(), CanonicalError> {
        let mut found = rules::shape(election, self.methods.as_ref());
        found.extend(rules::readiness(election, self.methods.as_ref(), now));
        // A group may have been deleted since it was chosen.
        found.extend(self.unknown_groups(election).await?);
        rules::require(found)
    }

    /// Checks the licence and takes a unit of `active_elections` for a draft
    /// (VH-LIC-004). The mark is stored first, so that a unit is returned by the
    /// scheduler if this server stops before the transition is written.
    async fn take_unit(
        &self,
        scope: &AccessScope,
        stored: Stored,
        now: DateTime<Utc>,
    ) -> Result<Stored, CanonicalError> {
        let tenant_id = stored.election.owner_tenant_id;
        let license = self.platform.license(tenant_id).await?;
        if stored.election.secrecy == Secrecy::Secret && !license.limits.secret_ballots {
            return Err(ElectionResourceError::failed_precondition()
                .with_precondition_violation(
                    "secrecy",
                    "the plan does not include secret ballots",
                    "SECRET_BALLOTS_NOT_LICENSED",
                )
                .create());
        }
        let mut marked = Change::of(&stored, stored.election.clone());
        marked.unit_held = true;
        marked.election.updated_at = now;
        let election = self.save(scope, marked).await?;
        let mut stored = Stored {
            election,
            revision: stored.revision + 1,
            unit_held: true,
        };
        match self.platform.take_unit(tenant_id, stored.election.id).await {
            Ok(license) => {
                stored.election.voter_limit = Some(license.limits.voters_per_election);
                Ok(stored)
            }
            Err(refused) => {
                self.return_unit(scope, &stored).await;
                Err(refused)
            }
        }
    }

    /// Writes a change that makes an election active, for which a unit is taken. When
    /// someone else changed or deleted the election meanwhile, the unit may be nobody's.
    async fn start(&self, scope: &AccessScope, change: Change) -> Result<Election, CanonicalError> {
        let id = change.election.id;
        let result = self.save(scope, change).await;
        if matches!(result, Err(CanonicalError::Aborted { .. }))
            && let Err(err) = self.return_stray_unit(id).await
        {
            tracing::error!(election_id = %id, error = %err, "active election not returned");
        }
        result
    }

    /// Returns a unit that no stored election accounts for: the election is deleted, or
    /// ended without a mark for the scheduler.
    pub(super) async fn return_stray_unit(&self, id: Uuid) -> Result<(), CanonicalError> {
        let stored = self.store.find(&AccessScope::allow_all(), id).await?;
        if stored.is_some_and(|s| s.unit_held || is_active(s.election.status)) {
            return Ok(());
        }
        self.platform.return_unit(id).await
    }

    /// Writes a change that ends an active election, then returns its unit.
    async fn finish(
        &self,
        scope: &AccessScope,
        change: Change,
    ) -> Result<Election, CanonicalError> {
        let mut stored = Stored {
            election: change.election.clone(),
            revision: change.revision + 1,
            unit_held: change.unit_held,
        };
        stored.election = self.save(scope, change).await?;
        self.return_unit(scope, &stored).await;
        Ok(stored.election)
    }

    /// Returns the unit of an election that is no longer active. A failure is not the
    /// caller's: the mark stays and the scheduler tries again.
    pub(super) async fn return_unit(&self, scope: &AccessScope, stored: &Stored) {
        let returned = async {
            self.platform.return_unit(stored.election.id).await?;
            let mut change = Change::of(stored, stored.election.clone());
            change.unit_held = false;
            self.save(scope, change).await
        };
        if let Err(err) = returned.await {
            tracing::warn!(election_id = %stored.election.id, error = %err, "active election not returned yet");
        }
    }

    pub(super) async fn save(
        &self,
        scope: &AccessScope,
        change: Change,
    ) -> Result<Election, CanonicalError> {
        let election = change.election.clone();
        if self.store.save(scope, change).await? {
            Ok(election)
        } else {
            Err(conflict())
        }
    }
}
