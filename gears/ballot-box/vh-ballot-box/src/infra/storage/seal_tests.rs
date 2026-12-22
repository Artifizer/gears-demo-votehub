//! What a sealed ballot shows without the key.

use super::*;
use crate::domain::test_support::{ADA, ELECTION, GRACE, ballot};

const SECRET: &str = "a secret of the tests, long enough";

#[test]
fn a_ballot_opens_only_with_its_key_and_for_its_election() {
    let seal = BallotSeal::new(SECRET).unwrap();
    let choices = ballot(ADA).choices;
    let mut sealed = seal.seal(ELECTION, &choices).unwrap();
    assert_eq!(seal.open(ELECTION, &sealed).unwrap(), choices);

    let other = BallotSeal::new("another secret of the tests").unwrap();
    assert!(other.open(ELECTION, &sealed).is_err());
    assert!(seal.open(Uuid::from_u128(1), &sealed).is_err());
    assert!(seal.open(ELECTION, &[]).is_err());
    *sealed.last_mut().unwrap() ^= 1;
    assert!(seal.open(ELECTION, &sealed).is_err());
}

#[test]
fn sealed_ballots_do_not_show_equal_choices_or_their_number() {
    let seal = BallotSeal::new(SECRET).unwrap();
    let full = ballot(GRACE).choices;
    let once = seal.seal(ELECTION, &full).unwrap();
    assert_ne!(once, seal.seal(ELECTION, &full).unwrap());
    assert_eq!(once.len(), seal.seal(ELECTION, &full[..1]).unwrap().len());
    assert_eq!(once.len(), seal.seal(ELECTION, &[]).unwrap().len());
}
