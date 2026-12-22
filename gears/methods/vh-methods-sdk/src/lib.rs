//! Voting method plugins (ADR-0013, DESIGN §5).
//!
//! A voting method is an in-process plugin: a crate implementing [`VotingMethodV1`],
//! registered in the `ClientHub` under the scope of its plugin instance and published
//! to Types Registry as an instance of [`PLUGIN_TYPE`] whose `properties` carry the
//! method's JSON schemas ([`plugin_instance`]). Election Manager validates question
//! settings, Ballot Box validates choices and Results Engine counts them through this
//! trait; the SPA renders the builder, the voting form and the results from the schemas.
//!
//! A method never logs or returns a choice in an error message (ADR-0006).

pub mod rules;

use std::fmt;

use serde_json::{Value, json};
use toolkit_gts::gts_id;
use uuid::Uuid;

/// Plugin type of voting methods, published by Election Manager.
pub const PLUGIN_TYPE: &str =
    gts_id!("cf.toolkit.plugins.plugin.v1~vh.votehub.methods.voting_method.v1~");

/// The plugin type's schema file, for the gear that publishes it.
pub const PLUGIN_TYPE_FILE: (&str, &str) = (
    "schemas/types/gts.cf.toolkit.plugins.plugin.v1~vh.votehub.methods.voting_method.v1~.schema.json",
    include_str!(
        "../schemas/types/gts.cf.toolkit.plugins.plugin.v1~vh.votehub.methods.voting_method.v1~.schema.json"
    ),
);

/// Vendor of VoteHub's own methods in plugin instances.
pub const VENDOR: &str = "vh";

/// Why a method refused a configuration or a choice. The message names the rule, never
/// the choice.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MethodError {
    /// The question's method settings are invalid.
    InvalidConfig(String),
    /// A ballot's choice breaks the method's rules.
    InvalidChoice(String),
    /// A stored result does not follow the method's result schema.
    UnknownResult(String),
}

impl fmt::Display for MethodError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfig(rule) => write!(f, "invalid method settings: {rule}"),
            Self::InvalidChoice(rule) => write!(f, "invalid choice: {rule}"),
            Self::UnknownResult(rule) => write!(f, "invalid result: {rule}"),
        }
    }
}

impl std::error::Error for MethodError {}

/// A voting method: its schemas, validation and counting rules (ADR-0013).
pub trait VotingMethodV1: Send + Sync {
    /// Its plugin instance id (`gts.cf.toolkit.plugins.plugin.v1~…~vh.votehub.methods.<name>.v1`),
    /// stored as a question's `method_type`.
    fn method_type(&self) -> &'static str;

    /// Name shown in the builder.
    fn display_name(&self) -> &'static str;

    /// JSON Schema of the question's method settings.
    fn config_schema(&self) -> Value;

    /// JSON Schema of one voter's choice for a question.
    fn ballot_schema(&self) -> Value;

    /// JSON Schema of a question's result.
    fn result_schema(&self) -> Value;

    /// Checks a question's settings against its options.
    ///
    /// # Errors
    /// [`MethodError::InvalidConfig`].
    fn validate_config(&self, config: &Value, options: &[Uuid]) -> Result<(), MethodError>;

    /// Checks one voter's choice.
    ///
    /// # Errors
    /// [`MethodError::InvalidChoice`].
    fn validate_choice(
        &self,
        config: &Value,
        options: &[Uuid],
        choice: &Value,
    ) -> Result<(), MethodError>;

    /// Counts the valid choices of a question into its result.
    ///
    /// # Errors
    /// [`MethodError::InvalidChoice`] for a choice that no longer validates.
    fn count(
        &self,
        config: &Value,
        options: &[Uuid],
        choices: &[Value],
    ) -> Result<Value, MethodError>;

    /// Adds the results of two disjoint sets of choices: `merge(count(a), count(b))` is
    /// `count(a and b)`. A running tally adds one ballot at a time this way, and a large
    /// election is counted page by page.
    ///
    /// # Errors
    /// [`MethodError::UnknownResult`] when one of them is not a result of this method.
    fn merge(&self, left: &Value, right: &Value) -> Result<Value, MethodError>;
}

/// The plugin instance document of `method`, published to Types Registry.
#[must_use]
pub fn plugin_instance(method: &dyn VotingMethodV1) -> Value {
    json!({
        "id": method.method_type(),
        "vendor": VENDOR,
        "priority": 0,
        "properties": {
            "display_name": method.display_name(),
            "config_schema": method.config_schema(),
            "ballot_schema": method.ballot_schema(),
            "result_schema": method.result_schema(),
        },
    })
}

/// [`plugin_instance`] with its GTS identifier, as `gts_publication` returns it.
///
/// # Errors
/// The method's type is not a valid GTS identifier.
pub fn publication(
    method: &dyn VotingMethodV1,
) -> Result<(::gts::GtsId, Value), ::gts::GtsIdError> {
    Ok((
        ::gts::GtsId::try_new(method.method_type())?,
        plugin_instance(method),
    ))
}

#[cfg(test)]
mod tests;
