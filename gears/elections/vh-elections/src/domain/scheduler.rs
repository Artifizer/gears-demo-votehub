//! What happens without a user: elections open and close at their times (VH-ELE-005),
//! and the licence's units and voter limits are kept right.
//!
//! Any number of servers may run this: every step is a write that names the revision it
//! was made from, so of two servers one succeeds and the other finds nothing to do.

use std::time::Duration;

use chrono::{DateTime, Utc};
use toolkit_canonical_errors::CanonicalError;
use toolkit_security::AccessScope;
use uuid::Uuid;
use vh_elections_sdk::models::ElectionStatus;

use super::ports::{Change, Stored, Work};
use super::service::ElectionService;
use super::transitions::By;

/// Elections handled per kind of work and round.
const BATCH: u64 = 100;
/// How long a transition may take before its unit counts as left behind.
const UNIT_GRACE: Duration = Duration::from_secs(60);

impl ElectionService {
    /// Opens and closes the elections that are due and returns the units left behind.
    /// A failed election is logged and tried again in the next round.
    ///
    /// # Errors
    /// The store does not answer.
    pub async fn run_due(&self, now: DateTime<Utc>) -> Result<(), CanonicalError> {
        for work in [
            Work::Open(now),
            Work::Close(now),
            Work::ReturnUnit(now - UNIT_GRACE),
        ] {
            for id in self.store.find_work(work, None, BATCH).await? {
                report(id, self.handle(work, id, now).await);
            }
        }
        Ok(())
    }

    /// Raises the voter limit of scheduled and open elections after an upgrade; a
    /// downgrade never lowers it (VH-LIC-006). Taking the unit again also repairs an
    /// election that lost its own.
    ///
    /// # Errors
    /// The store does not answer.
    pub async fn refresh_limits(&self, now: DateTime<Utc>) -> Result<(), CanonicalError> {
        let mut after = None;
        loop {
            let page = self.store.find_work(Work::Active, after, BATCH).await?;
            let Some(last) = page.last() else {
                return Ok(());
            };
            after = Some(*last);
            for id in page {
                report(id, self.refresh_limit(id, now).await);
            }
        }
    }

    async fn handle(&self, work: Work, id: Uuid, now: DateTime<Utc>) -> Result<(), CanonicalError> {
        let everything = AccessScope::allow_all();
        let Some(stored) = self.store.find(&everything, id).await? else {
            return Ok(());
        };
        match (work, stored.election.status) {
            (Work::Open(at), ElectionStatus::Scheduled) if stored.election.opens_at <= at => self
                .open(&everything, stored, By::Clock, now)
                .await
                .map(drop),
            (Work::Close(at), ElectionStatus::Open) if stored.election.closes_at <= at => self
                .close(&everything, stored, By::Clock, now)
                .await
                .map(drop),
            (Work::ReturnUnit(before), status)
                if stored.unit_held
                    && !is_active(status)
                    && stored.election.updated_at < before =>
            {
                self.return_unit(&everything, &stored).await;
                Ok(())
            }
            // Someone else was faster, or a manager moved the time.
            _ => Ok(()),
        }
    }

    async fn refresh_limit(&self, id: Uuid, now: DateTime<Utc>) -> Result<(), CanonicalError> {
        let everything = AccessScope::allow_all();
        let Some(stored) = self.store.find(&everything, id).await? else {
            return Ok(());
        };
        if !is_active(stored.election.status) {
            return Ok(());
        }
        let license = self
            .platform
            .take_unit(stored.election.owner_tenant_id, id)
            .await?;
        // It may have ended meanwhile, and its unit been returned before this one was taken.
        self.return_stray_unit(id).await?;
        let limit = Some(license.limits.voters_per_election);
        if limit <= stored.election.voter_limit {
            return Ok(());
        }
        self.raise_limit(&everything, &stored, limit, now).await
    }

    async fn raise_limit(
        &self,
        scope: &AccessScope,
        stored: &Stored,
        limit: Option<u32>,
        now: DateTime<Utc>,
    ) -> Result<(), CanonicalError> {
        let mut change = Change::of(stored, stored.election.clone());
        change.election.voter_limit = limit;
        change.election.updated_at = now;
        self.save(scope, change).await.map(drop)
    }
}

fn report(election_id: Uuid, result: Result<(), CanonicalError>) {
    match result {
        Ok(()) => {}
        // Another server or a manager changed the election meanwhile.
        Err(CanonicalError::Aborted { .. }) => {
            tracing::debug!(%election_id, "election changed meanwhile");
        }
        Err(err) => {
            tracing::warn!(%election_id, error = %err, "scheduled work on an election failed");
        }
    }
}

/// Whether an election of this status counts against `active_elections`.
pub(super) fn is_active(status: ElectionStatus) -> bool {
    matches!(status, ElectionStatus::Scheduled | ElectionStatus::Open)
}

#[cfg(test)]
#[path = "scheduler_tests.rs"]
mod scheduler_tests;
