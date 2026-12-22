//! The figures of the whole platform (VH-SA-001), put together from what each gear adds
//! and the tenants and users of Account Management.

use std::collections::BTreeMap;

use chrono::{Days, NaiveDate};
use vh_product_admin_sdk::models::{AdminFigures, DayCount, PlatformOverview};

use super::ports::Tenant;

/// Days shown, today included.
const DAYS: u64 = 30;

/// The first day shown when the last one is `today`.
#[must_use]
pub fn first_day(today: NaiveDate) -> NaiveDate {
    today
        .checked_sub_days(Days::new(DAYS - 1))
        .unwrap_or(NaiveDate::MIN)
}

/// The overview on `today`.
#[must_use]
pub fn overview(
    figures: Vec<AdminFigures>,
    tenants: &[Tenant],
    users: u64,
    today: NaiveDate,
) -> PlatformOverview {
    let organizations = || tenants.iter().filter(|tenant| tenant.is_organization);
    let mut all = AdminFigures::default();
    for figures in figures {
        all.active_elections += figures.active_elections;
        all.total_elections += figures.total_elections;
        all.ballots_per_day.extend(figures.ballots_per_day);
        for (plan, accounts) in figures.accounts_per_plan {
            *all.accounts_per_plan.entry(plan).or_default() += accounts;
        }
    }
    let signups = organizations().map(|tenant| DayCount {
        day: tenant.created_at.date_naive(),
        count: 1,
    });
    let organizations_total = count(organizations().count());
    PlatformOverview {
        organizations: organizations_total,
        departments: count(tenants.len()) - organizations_total,
        users,
        active_elections: all.active_elections,
        total_elections: all.total_elections,
        signups_per_day: every_day(signups, today),
        ballots_per_day: every_day(all.ballots_per_day, today),
        accounts_per_plan: all.accounts_per_plan,
    }
}

/// A count for each day shown, oldest first.
fn every_day(counts: impl IntoIterator<Item = DayCount>, today: NaiveDate) -> Vec<DayCount> {
    let days = first_day(today).iter_days().take_while(|day| *day <= today);
    let mut all: BTreeMap<NaiveDate, u64> = days.map(|day| (day, 0)).collect();
    for DayCount { day, count } in counts {
        if let Some(total) = all.get_mut(&day) {
            *total += count;
        }
    }
    all.into_iter()
        .map(|(day, count)| DayCount { day, count })
        .collect()
}

fn count(items: usize) -> u64 {
    u64::try_from(items).unwrap_or(u64::MAX)
}

#[cfg(test)]
mod tests {
    use chrono::{DateTime, NaiveDate, TimeDelta, Utc};
    use uuid::Uuid;
    use vh_product_admin_sdk::models::{AdminFigures, DayCount};

    use super::{first_day, overview};
    use crate::domain::ports::Tenant;

    #[test]
    fn the_figures_of_the_gears_are_added_up_and_every_day_is_shown() {
        let now = DateTime::<Utc>::from_timestamp(1_790_000_000, 0).unwrap();
        let today = now.date_naive();
        let tenant = |is_organization, days_ago| Tenant {
            id: Uuid::nil(),
            is_organization,
            created_at: now - TimeDelta::days(days_ago),
        };
        let ballots = |day: NaiveDate, count| AdminFigures {
            ballots_per_day: vec![DayCount { day, count }],
            accounts_per_plan: [("town_hall".to_owned(), 1)].into(),
            total_elections: 2,
            ..AdminFigures::default()
        };
        let tenants = [
            tenant(true, 0),
            tenant(true, 29),
            tenant(true, 30),
            tenant(false, 0),
        ];
        let figures = vec![
            ballots(today, 3),
            ballots(today, 4),
            ballots(first_day(today), 5),
        ];
        let shown = overview(figures, &tenants, 9, today);
        assert_eq!(
            (shown.organizations, shown.departments, shown.users),
            (3, 1, 9)
        );
        assert_eq!(shown.total_elections, 6);
        assert_eq!(shown.accounts_per_plan["town_hall"], 3);
        let ends = |days: &[DayCount]| (days.len(), days[0].count, days[29].count);
        assert_eq!(ends(&shown.ballots_per_day), (30, 5, 7));
        assert_eq!(ends(&shown.signups_per_day), (30, 1, 1));
        assert_eq!(shown.signups_per_day[29].day, today);
    }
}
