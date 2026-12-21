//! Multiple choice voting method (ADR-0013): between a minimum and a maximum of options per voter.
//!
//! [`MultipleChoice`] implements [`vh_methods_sdk::VotingMethodV1`]; the [`MethodMultiple`] gear
//! publishes its plugin instance to Types Registry and registers it in the `ClientHub`,
//! scoped by that instance. Phase 5 ships the schemas; validation and counting arrive
//! in phase 7.
#![deny(clippy::disallowed_methods)]

pub mod gear;
pub mod method;

pub use gear::MethodMultiple;
pub use method::MultipleChoice;
