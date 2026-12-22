//! Checks the methods share. Error messages name the rule, never the choice (ADR-0006).

use std::collections::BTreeMap;

use serde_json::Value;
use uuid::Uuid;

use crate::MethodError;

/// The question offers at least `minimum` options.
///
/// # Errors
/// [`MethodError::InvalidConfig`].
pub fn at_least(options: &[Uuid], minimum: usize) -> Result<(), MethodError> {
    if options.len() < minimum {
        return Err(MethodError::InvalidConfig(format!(
            "at least {minimum} option(s) are needed"
        )));
    }
    Ok(())
}

/// The settings `names`, all of them integers and nothing else.
///
/// # Errors
/// [`MethodError::InvalidConfig`].
pub fn integers<const N: usize>(config: &Value, names: [&str; N]) -> Result<[i64; N], MethodError> {
    let invalid = || {
        MethodError::InvalidConfig(format!(
            "expected exactly the integers {}",
            names.join(", ")
        ))
    };
    let settings = config
        .as_object()
        .filter(|settings| settings.len() == N)
        .ok_or_else(invalid)?;
    let mut values = [0; N];
    for (value, name) in values.iter_mut().zip(names) {
        *value = settings
            .get(name)
            .and_then(Value::as_i64)
            .ok_or_else(invalid)?;
    }
    Ok(values)
}

/// The only field of a choice.
///
/// # Errors
/// [`MethodError::InvalidChoice`].
pub fn fields(choice: &Value) -> Result<[(&str, &Value); 1], MethodError> {
    let object = choice.as_object().filter(|fields| fields.len() == 1);
    object
        .and_then(|fields| fields.iter().next())
        .map(|(name, value)| [(name.as_str(), value)])
        .ok_or_else(|| {
            MethodError::InvalidChoice("a choice is an object with one field".to_owned())
        })
}

/// An option id that belongs to the question.
///
/// # Errors
/// [`MethodError::InvalidChoice`].
pub fn option(options: &[Uuid], id: &Value) -> Result<Uuid, MethodError> {
    id.as_str()
        .and_then(|id| Uuid::parse_str(id).ok())
        .filter(|id| options.contains(id))
        .ok_or_else(|| MethodError::InvalidChoice("not an option of the question".to_owned()))
}

/// A zero per option, so an option without votes is still in the result.
#[must_use]
pub fn zeroes(options: &[Uuid]) -> BTreeMap<Uuid, u64> {
    options.iter().map(|option| (*option, 0)).collect()
}

/// The votes per option and the ballots of a result.
///
/// # Errors
/// [`MethodError::UnknownResult`].
pub fn counted(result: &Value) -> Result<(BTreeMap<Uuid, u64>, u64), MethodError> {
    let invalid = || MethodError::UnknownResult("expected `counts` and `total`".to_owned());
    let counts = serde_json::from_value(result["counts"].clone()).map_err(|_| invalid())?;
    let total = result["total"].as_u64().ok_or_else(invalid)?;
    Ok((counts, total))
}

/// The votes per option and the ballots of two results together.
///
/// # Errors
/// [`MethodError::UnknownResult`].
pub fn add(left: &Value, right: &Value) -> Result<(BTreeMap<Uuid, u64>, u64), MethodError> {
    let (mut counts, total) = counted(left)?;
    let (more, others) = counted(right)?;
    for (option, votes) in more {
        *counts.entry(option).or_default() += votes;
    }
    Ok((counts, total + others))
}
