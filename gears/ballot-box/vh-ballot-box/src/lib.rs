//! Ballot Box gear (DESIGN §5, §7.2).
//!
//! Accepts one ballot per voter and election, behind [`vh_ballot_box_sdk::BallotBoxApi`]
//! and its REST routes under `/cf/ballot-box/v1`. A ballot, the participation of its voter
//! and the event about it are written in one transaction; for secret ballots nothing
//! stored, published or logged relates the two (ADR-0006): the choices are encrypted while
//! the election runs, and mixed and written anew once it is over.
#![deny(clippy::disallowed_methods)]

pub mod api;
pub mod config;
pub mod contract;
pub mod domain;
pub mod gear;
pub mod gts;
pub mod infra;

pub use gear::BallotBox;
