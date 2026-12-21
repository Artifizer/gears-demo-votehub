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
   `.env` files.

Enforcement: `make hooks` installs [`tools/git-hooks/commit-msg`](tools/git-hooks/commit-msg),
which rejects a commit without a sign-off, with a malformed message, or with AI-tool
attribution. CI runs the same check on every commit of a pull request
([`.github/workflows/commit-rules.yml`](.github/workflows/commit-rules.yml)).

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
  (`elections`, `ballot_box`, `results`, `notifications`, `licensing`, `onboarding`,
  `admin`, `methods`, `audit`).
* Reuse platform base types and derive from them instead of inventing parallel ones:

  | Kind | Example |
  |------|---------|
  | resource type (PEP) | `gts.vh.votehub.elections.election.v1~` |
  | event type | `gts.cf.core.events.event.v1~vh.votehub.elections.opened.v1~` |
  | topic (instance) | `gts.cf.core.events.topic.v1~vh.votehub.elections.lifecycle.v1` |
  | consumer group (instance) | `gts.cf.core.events.consumer_group.v1~vh.votehub.results.engine.v1` |
  | resource group type | `gts.cf.core.rg.group.v2~vh.votehub.elections.collection.v1~` |
  | licensed resource | `gts.cf.core.lic.res.v1~vh.votehub.elections.secret_ballots.v1~` |
  | plugin type / instance | `gts.cf.core.toolkit.plugin.v1~vh.votehub.methods.voting_method.v1~` / `gts.cf.core.toolkit.plugin.v1~vh.votehub.methods.voting_method.v1~vh.votehub.methods.rating.v1` |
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
