//! Onboarding gear (DESIGN §5, §6.5; ADR-0018).
//!
//! Serves [`vh_onboarding_sdk::OnboardingApi`] under `/cf/onboarding/v1`: sign-up with an
//! email and password or after a social sign-in, and invitations. It creates the
//! organization, the user, the roles and the licence through the platform's own APIs, and
//! loads the demo data when the server starts.
#![deny(clippy::disallowed_methods)]

pub mod api;
pub mod config;
pub mod contract;
pub mod demo_data;
pub mod domain;
pub mod gear;
pub mod gts;
pub mod infra;

pub use gear::Onboarding;
