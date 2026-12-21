//! Single choice voting method (ADR-0013): one option per voter.
//!
//! [`SingleChoice`] implements [`vh_methods_sdk::VotingMethodV1`]; the [`MethodSingle`] gear
//! publishes its plugin instance to Types Registry and registers it in the `ClientHub`,
//! scoped by that instance. Phase 5 ships the schemas; validation and counting arrive
//! in phase 7.
#![deny(clippy::disallowed_methods)]

pub mod gear;
pub mod method;

pub use gear::MethodSingle;
pub use method::SingleChoice;
