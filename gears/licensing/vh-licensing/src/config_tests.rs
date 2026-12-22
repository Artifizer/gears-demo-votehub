use super::LicensingConfig;
use vh_licensing_sdk::models::PlanId;

#[test]
fn the_default_catalog_is_the_one_of_the_prd() {
    let config = LicensingConfig::default();
    config.validate().unwrap();
    let limits: Vec<(u32, u32, bool)> = config
        .catalog
        .iter()
        .map(|p| {
            (
                p.limits.voters_per_election,
                p.limits.active_elections,
                p.limits.secret_ballots,
            )
        })
        .collect();
    assert_eq!(limits, [(25, 1, false), (200, 2, true), (10_000, 10, true)]);
    assert_eq!(config.default_plan, PlanId::ShowOfHands);
}

#[test]
fn a_catalog_with_a_missing_plan_or_a_zero_limit_is_refused() {
    let mut missing = LicensingConfig::default();
    missing.catalog.pop();
    assert!(missing.validate().is_err());
    let mut zero = LicensingConfig::default();
    zero.catalog[0].limits.active_elections = 0;
    assert!(zero.validate().is_err());
}
