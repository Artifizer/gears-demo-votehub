//! GTS documents shipped as JSON files.
//!
//! A gear lists its files with [`gts_files!`](crate::gts_files) and returns
//! [`documents`] from the `entities` function of `#[toolkit::gear(gts_publication(..))]`,
//! so the runtime publishes them before any `init`. A Type Schema names itself in
//! `$id` (`gts://<id>`), an Instance in `id`; the file is named after that id.

use anyhow::{Context, bail};
use serde_json::Value;

/// A file of a gear's `schemas/` directory: its path relative to the crate and its text.
pub type GtsFile = (&'static str, &'static str);

/// The files of a gear's `schemas/` directory, embedded at compile time.
///
/// ```ignore
/// const FILES: &[vh_gear_support::GtsFile] = vh_gear_support::gts_files![
///     "schemas/types/gts.vh.votehub.elections.election.v1~.schema.json",
/// ];
/// ```
#[macro_export]
macro_rules! gts_files {
    ($($path:literal),* $(,)?) => {
        &[$(($path, include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/", $path)))),*]
    };
}

/// Parses the files and pairs each document with its GTS identifier.
///
/// # Errors
/// A file that is not JSON, has no `$id` or `id`, carries an invalid GTS identifier,
/// or is not named after its identifier.
pub fn documents(files: &[GtsFile]) -> anyhow::Result<Vec<(::gts::GtsId, Value)>> {
    files
        .iter()
        .map(|(path, text)| {
            let document: Value =
                serde_json::from_str(text).with_context(|| format!("{path}: not JSON"))?;
            let id = identifier(&document).with_context(|| format!("{path}: no `$id` or `id`"))?;
            let name = path.rsplit('/').next().unwrap_or(path);
            let stem = name
                .strip_suffix(".schema.json")
                .or_else(|| name.strip_suffix(".json"))
                .unwrap_or(name);
            if stem != id {
                bail!("{path}: file name does not match its identifier {id}");
            }
            let gts_id = ::gts::GtsId::try_new(id)
                .map_err(|e| anyhow::anyhow!("{path}: invalid GTS identifier {id}: {e}"))?;
            Ok((gts_id, document))
        })
        .collect()
}

/// The identifier of a document: `$id` without its `gts://` scheme, else `id`.
fn identifier(document: &Value) -> Option<&str> {
    document
        .get("$id")
        .and_then(Value::as_str)
        .map(|id| id.strip_prefix("gts://").unwrap_or(id))
        .or_else(|| document.get("id").and_then(Value::as_str))
}

#[cfg(test)]
#[path = "gts_tests.rs"]
mod gts_tests;
