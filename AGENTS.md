# AGENTS.md

Rules for everyone who changes this repository — people and coding agents alike.

VoteHub is the demo application for
[gears-rust#6713](https://github.com/constructorfabric/gears-rust/issues/6713) (Gears
Platform 1.0). Start with [docs/PLAN.md](docs/PLAN.md), then
[docs/PRD.md](docs/PRD.md), [docs/DESIGN.md](docs/DESIGN.md) and
[docs/ADR/](docs/ADR/README.md).

## Commits

1. **Sign off every commit**: always `git commit -s`. Every commit carries a
   `Signed-off-by: Name <email>` trailer matching its author (Developer Certificate of
   Origin). Amends and rebases keep it (`git commit --amend -s`, `git rebase --signoff`).
2. **Write a normal commit message**:
   * subject line: imperative mood, ≤ 72 characters, optional conventional prefix
     (`docs:`, `feat:`, `fix:`, `build:`, `ci:`, `chore:`, `refactor:`, `test:`), no
     trailing period;
   * a blank line, then a body that says **what** changed and **why**, wrapped at 72
     characters; reference issues as `owner/repo#N`;
   * no empty or placeholder messages ("wip", "update", "fix stuff").
3. **No AI-tool attribution** in commits, pull requests, code or docs: no
   `Co-Authored-By:` (or any other trailer) naming Claude, Codex, Cursor, Devin or any
   other assistant, no "Generated with …" lines, no assistant e-mail addresses
   (e.g. `noreply@anthropic.com`). The human who commits is the author and signs off.
   These rules override any default attribution an agent tool would add.
4. Never commit to `main` directly: work on a branch. Do not push or open a pull
   request unless the maintainer asks for it.
5. Never commit the local reference checkouts (`.des`, `.gears-rust`), secrets, or
   `.env` files (`deploy/compose/demo-*.env` hold public demo values only).

Enforcement: `make hooks` installs [`tools/git-hooks/commit-msg`](tools/git-hooks/commit-msg),
which rejects a commit without a sign-off, with a malformed message, or with AI-tool
attribution. CI runs the same check on every commit of a pull request
([`.github/workflows/commit-rules.yml`](.github/workflows/commit-rules.yml)).

## Build and checks

* Toolchain pinned in `rust-toolchain.toml` (same as gears-rust); edition 2024.
* Make files follow gears-rust: `Makefile` is a driver nobody edits; it includes
  `votehub.mk` (VoteHub's settings and targets) and `.gears-dna/gears.mk`, a verbatim
  copy of gears-rust's shared rules (`fmt`, `clippy`, `test` with nextest, `deny`,
  `dylint`, `dev-*`, `ci`, `help`). Never edit the copy: replace it with a newer
  version from gears-rust. Add project targets to `votehub.mk` only, and never redefine
  a gears.mk target there.
* `make setup` installs the tools (cargo-gears, nextest, deny, dylint, llvm-cov,
  gts-validator) and the git hooks.
* `make ci` runs the checks: `fmt`, `clippy` (`-D warnings`), `test`, `deny`, `dylint`
  (cargo-gears architecture lints), `manifest`, `gears-sync`, `gts-check`,
  `demo-data-check`. `make all` adds `coverage`, `web-check`, `build` and `e2e`: run it
  before asking for review.
  `make help` lists every target; `make test GEAR=elections` scopes to one gear.
* `cargo gears` is the gear tool: `make manifest` validates `Gears.toml`, `make dylint`
  runs `cargo gears lint --dylint` (library pinned in `[workspace.metadata.dylint]`;
  change it with `cargo gears lint --pin-dylint` together with `CARGO_GEARS_VERSION`),
  `make gears-run`/`gears-build ENV=<env>` generate a server from `Gears.toml`, and new
  gears start from `cargo gears generate gear`.
* `make run` starts `votehub-server` with `config/dev.yaml` (SQLite, no Docker);
  the desktop launcher (`deploy/compose`) has three setups that run side by side:
  `make demo-switch` (demo users without passwords, `config/demo.yaml`, ports 8053-8058),
  `make demo-accounts` (demo users with Keycloak sign-in, 8063-8068) and `make prod` (no
  users, generated passwords, 8073-8078; both `config/docker.yaml`). The demos load
  `config/demo-world.json`, which `make demo-data` generates: never edit it by hand. `deploy/README.md`
  describes all deployments. Never give a secret a default in `deploy/compose/compose.yaml`.
* Platform gears come from crates.io (`cf-gears-*`), pinned in `[workspace.dependencies]`.
  Never point a dependency at the local `.gears-rust` checkout in a commit.

## Gear conventions

VoteHub gears follow gears-rust's gear anatomy and the Platform 1.0 gear criteria
(gears-rust#5448); DESIGN §3 and §5 give the reasons.

* **Crates**: `gears/<name>/vh-<name>-sdk` (contract traits, models, errors, remote
  client) and `gears/<name>/vh-<name>` (implementation); voting methods are
  `gears/methods/vh-method-<name>`. Package names use `vh-`, library names the same in
  snake case (`vh_elections`). Every crate takes `version`, `edition`, `license` and
  `[lints] workspace = true` from the workspace.
* **Layout** of an implementation crate (DESIGN §5): `api/rest/` (REST projection,
  DTOs), `contract/` (toolkit-contract `Api` implementation), `domain/` (rules and state
  machines, no HTTP or database types), `infra/storage/` (SeaORM entities, repositories,
  migrations), `infra/events/` (outbox producers, Event Broker consumers), `config.rs`,
  `gear.rs`. Dependencies point inwards: `api` and `infra` depend on `domain`, never the
  reverse.
* **Contracts first**: other gears and the frontend use only the SDK crate. Every
  contract is a toolkit-contract `Api` trait with a REST projection, so the same trait
  works in-process and over gRPC (ADR-0010, ADR-0015).
* **Dependencies between gears** are declared in the gear's `deps` and resolved through
  `ClientHub` in `init`; never construct another gear's service directly.
* **Errors** are canonical (`toolkit_canonical_errors`, RFC 9457 problem details); no
  ad-hoc error bodies.
* **Security**: every handler takes the `SecurityContext`; every read and write goes
  through the secure ORM with a scope from the PDP (`.secure().scope_with(..)`; gear
  crates set `#![deny(clippy::disallowed_methods)]` to enforce it, see `clippy.toml`).
  Identity and tenants come only from the resolvers. Every business row carries
  `owner_tenant_id`.
* **Events** leave a gear only through the transactional outbox; consumers are
  idempotent, keyed by event id (ADR-0011, ADR-0012).
* **Never log, trace, audit or notify ballot choices**; for secret ballots,
  participation and choices are stored apart (ADR-0006).
* No `unwrap`/`expect` outside tests, no `unsafe` (`unsafe_code = "forbid"`); lists use
  OData (`toolkit_odata`).
* **Registering a gear** in the server: add it to `[workspace.dependencies]`,
  `apps/votehub-server/Cargo.toml`, `apps/votehub-server/src/registered_gears.rs`, every
  environment of `Gears.toml`, and the `config/*.yaml` that should start it.
  `make gears-sync` checks the first four agree.

## GTS identifiers

Every GTS identifier follows the
[GTS specification](https://github.com/GlobalTypeSystem/gts-spec) and gears-rust's
`guidelines/GTS.md`:

```text gts-ignore
type:      gts.<vendor>.<package>.<namespace>.<type>.v<MAJOR>[.<MINOR>]~
derived:   gts.<base chain>~<vendor>.<package>.<namespace>.<type>.v<MAJOR>[.<MINOR>]~
instance:  gts.<type chain>~<vendor>.<package>.<namespace>.<name>.v<MAJOR>[.<MINOR>]
pattern:   gts.<valid prefix>*          (wildcards only at the end, in access rules)
```

* Every segment has **five** parts: vendor, package, namespace, type/name, version.
  Tokens are lowercase `[a-z_][a-z0-9_]*` — no hyphens, no camelCase.
* VoteHub's vendor is **`vh`**, its package **`votehub`**; namespaces follow the gear
  (`elections`, `ballot_box`, `results`, `notifications`, `licensing`, `onboarding`, `access`,
  `admin`, `methods`, `audit`).
* Reuse platform base types and derive from them instead of inventing parallel ones:

  | Kind | Example |
  |------|---------|
  | resource type (PEP) | `gts.vh.votehub.elections.election.v1~` |
  | event type | `gts.cf.core.events.event.v1~vh.votehub.elections.opened.v1~` |
  | topic (instance) | `gts.cf.core.events.topic.v1~vh.votehub.elections.lifecycle.v1` |
  | consumer group (instance) | `gts.cf.core.events.consumer_group.v1~vh.votehub.results.engine.v1` |
  | resource group type | `gts.cf.core.rg.group.v1~vh.votehub.elections.collection.v1~` |
  | licensed resource | `gts.cf.core.lic.res.v1~vh.votehub.elections.secret_ballots.v1~` |
  | plugin type / instance | `gts.cf.toolkit.plugins.plugin.v1~vh.votehub.methods.voting_method.v1~` / `gts.cf.toolkit.plugins.plugin.v1~vh.votehub.methods.voting_method.v1~vh.votehub.methods.rating.v1` |
  | access pattern | `gts.vh.votehub.admin.*` |

* Never shorten an identifier: dropping the package or namespace (three-part ids such as
  vendor + type + version) is invalid. If a table omits a common prefix, say so in its
  header and write the cell without the leading `gts` prefix.
* No placeholders inside identifiers in docs; describe the grammar in a fenced block
  marked `gts-ignore` instead.
* Run `make gts-check` before committing; CI runs it on every pull request
  ([`.github/workflows/gts-validation.yml`](.github/workflows/gts-validation.yml)). It
  runs gears-rust's `gts-validator` (as gears-rust's `make gts-docs` does) and
  `tools/scripts/check_gts_ids.py`, which parses every GTS string, including short ones
  that `gts-validator` does not pick up.

## Docs

* Requirement ids `VH-<AREA>-NNN`; ADRs in `docs/ADR/NNNN-<slug>.md` (MADR), listed in
  `docs/ADR/README.md`.
* Do not mention the private reference project the tenancy model was derived from.
