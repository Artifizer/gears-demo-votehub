//! Onboarding domain: sign-up, invitations and the demo data (no HTTP or database types).

pub mod demo;
pub mod limiter;
pub mod platform;
pub mod service;

pub use platform::Platform;
pub use service::SignupService;
