//! Onboarding domain: sign-up, invitations, GitHub imports and the demo data (no HTTP or database types).

pub mod demo;
mod demo_votes;
pub mod github;
pub mod limiter;
pub mod platform;
pub mod service;

pub use github::GithubImports;
pub use platform::Platform;
pub use service::SignupService;
