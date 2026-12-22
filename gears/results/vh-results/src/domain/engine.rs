//! What Results Engine does without a user (DESIGN §7.3, ADR-0011): it counts ballots from
//! the `accepted` events, compares the totals with Ballot Box after closing, tells the
//! voters about a release and publishes the live figures.
//!
//! Events make the figures current; Ballot Box makes them right. An event is applied once,
//! in the transaction that records its id. Whatever an event did not bring (the broker
//! resolves the tenants a consumer reads once a minute, so it may pass over the first
//! events of a new organization) the periodic [`Engine::sweep`] repairs from Election
//! Manager and Ballot Box.
//!
//! Any number of servers may run this: every write names the revision it was made from.

use std::sync::Arc;
use std::time::Duration;

use chrono::{DateTime, DurationRound, TimeDelta, Utc};
use toolkit_canonical_errors::CanonicalError;
use toolkit_macros::domain_model;
use toolkit_security::AccessScope;
use uuid::Uuid;
use vh_ballot_box_sdk::models::Choice;
use vh_elections_sdk::models::{Election, ElectionStatus, ResultsVisibility, Secrecy};
use vh_results_sdk::models::TurnoutHour;

use super::ports::{
    Ballots, Change, Elections, Figures, Methods, Notice, Phase, Reconciled, Recorder,
    ResultsStore, StoreError, Work,
};
use super::tally;

/// Elections handled per kind of work and page.
const BATCH: u64 = 100;
/// Attempts to write a change while others change the same figures.
const ATTEMPTS: u32 = 5;
/// How long applied event ids are kept.
const REMEMBER_EVENTS: TimeDelta = TimeDelta::days(30);

/// When the engine may trust what it has.
#[domain_model]
#[derive(Debug, Clone, Copy)]
pub struct Timing {
    /// A ballot accepted at the last moment may be stored this long after the close.
    pub settle: Duration,
    /// How long after the close the events of all stored ballots are waited for.
    pub late_events: Duration,
    /// Figures of an open election unchanged for this long are compared with Ballot Box.
    pub quiet: Duration,
}

impl Default for Timing {
    fn default() -> Self {
        Self {
            settle: Duration::from_secs(1),
            late_events: Duration::from_secs(10),
            quiet: Duration::from_secs(10),
        }
    }
}

/// What an event says. No `Debug`: it may hold choices.
#[domain_model]
#[derive(Clone)]
pub enum Fact {
    /// Voting has started.
    Opened,
    /// A ballot is stored; with its choices when the ballot is open.
    Accepted(Vec<Choice>),
    /// Voting has ended.
    Closed,
    /// A manager released the results.
    Released,
}

/// An event about an election. No `Debug`, as [`Fact`].
#[domain_model]
#[derive(Clone)]
pub struct Happened {
    /// Event id.
    pub event_id: Uuid,
    /// The election.
    pub election_id: Uuid,
    /// When.
    pub at: DateTime<Utc>,
    /// What.
    pub fact: Fact,
}

/// See the module.
#[domain_model]
pub struct Engine {
    store: Arc<dyn ResultsStore>,
    elections: Arc<dyn Elections>,
    ballots: Arc<dyn Ballots>,
    methods: Arc<dyn Methods>,
    timing: Timing,
}

impl Engine {
    /// An engine over the other gears.
    #[must_use]
    pub fn new(
        store: Arc<dyn ResultsStore>,
        elections: Arc<dyn Elections>,
        ballots: Arc<dyn Ballots>,
        methods: Arc<dyn Methods>,
        timing: Timing,
    ) -> Self {
        Self {
            store,
            elections,
            ballots,
            methods,
            timing,
        }
    }

    async fn load(&self, id: Uuid) -> Result<Option<Figures>, CanonicalError> {
        Ok(self.store.find(&AccessScope::allow_all(), id).await?)
    }

    /// The stored figures, or new ones for an election that has opened; none when there
    /// is no such election. The flag says whether they are new.
    async fn figures(&self, id: Uuid) -> Result<Option<(Figures, bool)>, CanonicalError> {
        if let Some(figures) = self.load(id).await? {
            return Ok(Some((figures, false)));
        }
        let Some(election) = self.elections.get(id).await? else {
            return Ok(None);
        };
        Ok(self.start(&election)?.map(|figures| (figures, true)))
    }

    fn start(&self, election: &Election) -> Result<Option<Figures>, CanonicalError> {
        let phase = match election.status {
            ElectionStatus::Draft | ElectionStatus::Scheduled => return Ok(None),
            ElectionStatus::Open => Phase::Open,
            ElectionStatus::Closed => Phase::Closed,
            ElectionStatus::Released => Phase::Released,
        };
        let secret = election.secrecy == Secrecy::Secret;
        let eligible = election.eligible_count.unwrap_or_default();
        Ok(Some(Figures {
            election_id: election.id,
            owner_tenant_id: election.owner_tenant_id,
            collection_id: election.collection_group_id,
            revision: 0,
            phase,
            secret,
            live: !secret && election.results_visibility == ResultsVisibility::Live,
            eligible,
            quorum_votes: tally::quorum_votes(election.quorum, eligible),
            participated: 0,
            seq: 1,
            published_seq: 0,
            updated_at: election.updated_at,
            closed_at: (phase != Phase::Open).then_some(election.closes_at),
            reconciled: None,
            released_at: election.released_at,
            announced_through: None,
            announced: false,
            tallies: tally::empty(self.methods.as_ref(), election)?,
        }))
    }

    /// Applies an event through `recorder`, once; `false` when there was nothing to
    /// write.
    ///
    /// # Errors
    /// The store or another gear does not answer: the event has to be delivered again.
    pub async fn apply(
        &self,
        recorder: &dyn Recorder,
        event: &Happened,
    ) -> Result<bool, CanonicalError> {
        for _ in 0..ATTEMPTS {
            let Some((figures, is_new)) = self.figures(event.election_id).await? else {
                return Ok(false);
            };
            let mut change = self.after(figures, event)?;
            change.is_new = is_new;
            match recorder.record(change).await {
                Err(StoreError::Changed) => {}
                Err(err) => return Err(err.into()),
                Ok(_) => return Ok(true),
            }
        }
        Err(StoreError::Changed.into())
    }

    /// The figures after an event.
    fn after(&self, mut figures: Figures, event: &Happened) -> Result<Change, CanonicalError> {
        let mut history = None;
        match &event.fact {
            Fact::Opened => {}
            // Released figures are final, and hold every ballot.
            Fact::Accepted(_) if figures.phase == Phase::Released => {}
            Fact::Accepted(choices) => {
                if figures.reconciled.take().is_none() {
                    if !figures.secret {
                        figures.tallies = tally::add(
                            self.methods.as_ref(),
                            &figures.tallies,
                            vec![choices.clone()],
                        )?;
                    }
                    figures.participated += 1;
                    figures.seq += 1;
                    figures.updated_at = event.at;
                    history = hour(event.at, 1);
                }
                // Else a ballot stored while the totals were compared, or an event later
                // than that: the ballots are compared again.
            }
            Fact::Closed => close(&mut figures, event.at),
            Fact::Released => {
                close(&mut figures, event.at);
                figures.phase = Phase::Released;
                figures.released_at.get_or_insert(event.at);
            }
        }
        let mut change = Change::of(figures);
        change.event_id = Some(event.event_id);
        change.history = history;
        Ok(change)
    }

    /// Counts the stored ballots of an election.
    async fn count(&self, figures: &Figures) -> Result<Count, CanonicalError> {
        let counts = self.ballots.counts(figures.election_id).await?;
        let mut counted = Count {
            tallies: tally::cleared(self.methods.as_ref(), &figures.tallies)?,
            participations: counts.participations,
            ballots: counts.sealed_ballots,
            read: 0,
        };
        let mut cursor = None;
        loop {
            let (page, next) = self.ballots.page(figures.election_id, cursor).await?;
            counted.read += page.len() as u64;
            counted.tallies = tally::add(self.methods.as_ref(), &counted.tallies, page)?;
            if next.is_none() {
                return Ok(counted);
            }
            cursor = next;
        }
    }

    /// Compares the totals of a closed election and stores what was counted (VH-RES-012).
    ///
    /// The events of a ballot may arrive after the close, so while fewer were seen than
    /// ballots are stored, the comparison waits, for at most [`Timing::late_events`].
    /// After that the stored ballots decide: they are the record, events only report it.
    ///
    /// # Errors
    /// The store or another gear does not answer.
    pub async fn reconcile(&self, id: Uuid, now: DateTime<Utc>) -> Result<(), CanonicalError> {
        let Some(mut figures) = self.load(id).await? else {
            return Ok(());
        };
        let before = figures.reconciled;
        if figures.phase == Phase::Open || before.is_some_and(|r| r.matched) {
            return Ok(());
        }
        let found = self.count(&figures).await?;
        let closed_at = figures.closed_at.unwrap_or(now);
        if figures.participated < found.read && now - closed_at < delta(self.timing.late_events) {
            return Ok(());
        }
        if figures.participated != found.read {
            tracing::warn!(
                election_id = %id,
                events = figures.participated,
                ballots = found.read,
                "the figures from events are replaced by the stored ballots"
            );
        }
        let matched = found.participations == found.ballots
            && found.ballots == found.read
            && tally::all_counted(&found.tallies, found.read);
        if !matched {
            tracing::error!(
                election_id = %id,
                participations = found.participations,
                ballots = found.ballots,
                counted = found.read,
                "the totals of an election differ"
            );
        }
        let outcome = Reconciled {
            matched,
            participations: found.participations,
            ballots: found.ballots,
            counted: found.read,
            at: now,
        };
        if before.is_some_and(|b| Reconciled { at: now, ..b } == outcome) {
            return Ok(());
        }
        figures.reconciled = Some(outcome);
        figures.participated = found.read;
        figures.tallies = found.tallies;
        figures.seq += 1;
        figures.updated_at = now;
        let mut change = Change::of(figures);
        change.notices.push(Notice::Reconciled);
        self.save(change).await
    }

    /// Writes a change; when someone else was faster, the next round looks again.
    async fn save(&self, change: Change) -> Result<(), CanonicalError> {
        match self.store.record(change).await {
            Ok(_) | Err(StoreError::Changed) => Ok(()),
            Err(err) => Err(err.into()),
        }
    }

    /// The work that follows an event: comparing the totals and announcing releases.
    ///
    /// # Errors
    /// The store does not answer.
    pub async fn run_due(&self, now: DateTime<Utc>) -> Result<(), CanonicalError> {
        let settled = now - delta(self.timing.settle);
        for id in self.work(Work::Reconcile(settled)).await? {
            report(id, self.reconcile(id, now).await);
        }
        for id in self.work(Work::Announce).await? {
            report(id, self.announce(id).await);
        }
        Ok(())
    }

    async fn work(&self, work: Work) -> Result<Vec<Uuid>, CanonicalError> {
        let mut found = Vec::new();
        loop {
            let page = self
                .store
                .find_work(work, found.last().copied(), BATCH)
                .await?;
            let is_last = page.len() < usize::try_from(BATCH).unwrap_or(usize::MAX);
            found.extend(page);
            if is_last {
                return Ok(found);
            }
        }
    }

    /// Repairs what events did not bring: see the module.
    ///
    /// # Errors
    /// The store or Election Manager does not answer.
    pub async fn sweep(&self, now: DateTime<Utc>) -> Result<(), CanonicalError> {
        self.store.forget_events(now - REMEMBER_EVENTS).await?;
        for (id, status) in self.elections.active().await? {
            report(id, self.catch_up(id, status, now).await);
        }
        for id in self.work(Work::AwaitRelease).await? {
            report(id, self.find_release(id, now).await);
        }
        for id in self
            .work(Work::Quiet(now - delta(self.timing.quiet)))
            .await?
        {
            report(id, self.repair(id, now).await);
        }
        for id in self.work(Work::Mismatched).await? {
            report(id, self.reconcile(id, now).await);
        }
        Ok(())
    }

    /// Notices an election whose opening or closing was missed.
    async fn catch_up(
        &self,
        id: Uuid,
        status: ElectionStatus,
        now: DateTime<Utc>,
    ) -> Result<(), CanonicalError> {
        let Some((mut figures, is_new)) = self.figures(id).await? else {
            return Ok(());
        };
        let ended = status == ElectionStatus::Closed && figures.phase == Phase::Open;
        if !is_new && !ended {
            return Ok(());
        }
        if ended {
            close(&mut figures, now);
        }
        let mut change = Change::of(figures);
        change.is_new = is_new;
        self.save(change).await
    }

    /// Notices a release whose event was missed.
    async fn find_release(&self, id: Uuid, now: DateTime<Utc>) -> Result<(), CanonicalError> {
        let released = self.elections.get(id).await?;
        let Some(released) = released.filter(|e| e.status == ElectionStatus::Released) else {
            return Ok(());
        };
        let Some(mut figures) = self.load(id).await? else {
            return Ok(());
        };
        figures.phase = Phase::Released;
        figures.released_at = Some(released.released_at.unwrap_or(now));
        self.save(Change::of(figures)).await
    }

    /// Compares the figures of an open election with Ballot Box and counts again when
    /// they differ. A ballot whose event is on its way may be counted twice until the
    /// next comparison.
    async fn repair(&self, id: Uuid, now: DateTime<Utc>) -> Result<(), CanonicalError> {
        let Some(mut figures) = self.load(id).await? else {
            return Ok(());
        };
        let stored = self.ballots.counts(id).await?.sealed_ballots;
        if figures.phase != Phase::Open || stored == figures.participated {
            return Ok(());
        }
        let known = figures.participated;
        // Secret ballots cannot be read while voting: there is only a number to repair.
        if figures.secret {
            figures.participated = stored;
        } else {
            let found = self.count(&figures).await?;
            figures.participated = found.read;
            figures.tallies = found.tallies;
        }
        tracing::info!(election_id = %id, known, stored, "figures of an open election repaired");
        figures.seq += 1;
        figures.updated_at = now;
        let missed = figures.participated.saturating_sub(known);
        let mut change = Change::of(figures);
        change.history = hour(now, missed).filter(|hour| hour.accepted > 0);
        self.save(change).await
    }

    /// Tells the voters of a released election, page by page: after a restart it goes on
    /// where it stopped.
    async fn announce(&self, id: Uuid) -> Result<(), CanonicalError> {
        loop {
            let Some(mut figures) = self.load(id).await?.filter(|figures| !figures.announced)
            else {
                return Ok(());
            };
            let voters = self.elections.voters(id, figures.announced_through).await?;
            figures.announced = voters.is_empty();
            if let Some(last) = voters.last() {
                figures.announced_through = Some(*last);
            }
            let mut change = Change::of(figures);
            change.notices = voters.into_iter().map(Notice::ReleasedTo).collect();
            self.save(change).await?;
        }
    }

    /// Publishes the figures that changed since they were last published: absolute
    /// values, so a lost or merged update does no harm (DESIGN §8.2).
    ///
    /// # Errors
    /// The store does not answer.
    pub async fn publish(&self) -> Result<(), CanonicalError> {
        for id in self.work(Work::Publish).await? {
            let Some(mut figures) = self.load(id).await? else {
                continue;
            };
            figures.published_seq = figures.seq;
            let mut notices = vec![Notice::Turnout];
            // A secret ballot has no tally events, not even after the end (VH-LIVE-004).
            if !figures.secret {
                notices.push(Notice::Tally);
                if figures.live {
                    notices.push(Notice::PublicTally);
                }
            }
            let mut change = Change::of(figures);
            change.notices = notices;
            report(id, self.save(change).await);
        }
        Ok(())
    }
}

/// The stored ballots of an election, counted.
#[domain_model]
struct Count {
    tallies: Vec<super::ports::Tally>,
    participations: u64,
    ballots: u64,
    read: u64,
}

fn close(figures: &mut Figures, at: DateTime<Utc>) {
    if figures.phase == Phase::Open {
        figures.phase = Phase::Closed;
        figures.closed_at = Some(at);
    }
}

fn hour(at: DateTime<Utc>, accepted: u64) -> Option<TurnoutHour> {
    let hour = at.duration_trunc(TimeDelta::hours(1)).ok()?;
    Some(TurnoutHour { hour, accepted })
}

fn delta(duration: Duration) -> TimeDelta {
    TimeDelta::from_std(duration).unwrap_or(TimeDelta::MAX)
}

fn report(election_id: Uuid, result: Result<(), CanonicalError>) {
    if let Err(err) = result {
        tracing::warn!(%election_id, error = %err, "work on the results of an election failed");
    }
}

#[cfg(test)]
#[path = "engine_tests.rs"]
mod engine_tests;
