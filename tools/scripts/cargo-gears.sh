#!/usr/bin/env bash
# Run a `cargo gears` command that generates a server (run, build, deploy) and put
# Cargo.toml and Cargo.lock back afterwards. While it runs, cargo gears adds
# `.gears/<name>` to the workspace members and pins dependencies; the committed
# workspace must not keep those edits. The files are restored on any exit, Ctrl-C
# included.
set -euo pipefail
cd "$(dirname "$0")/../.."

backup="$(mktemp -d "${TMPDIR:-/tmp}/votehub-cargo-gears.XXXXXX")"
cp Cargo.toml Cargo.lock "$backup/"

restore() {
  cp "$backup/Cargo.toml" "$backup/Cargo.lock" .
  rm -f "$backup/Cargo.toml" "$backup/Cargo.lock"
  rmdir "$backup"
}
trap restore EXIT

cargo gears "$@"
