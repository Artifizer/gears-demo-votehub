# VoteHub's make file: settings for .gears-dna/gears.mk, then VoteHub's own targets.
#
# The driver Makefile includes this file first, then .gears-dna/gears.mk, which holds
# the shared gears rules: fmt, clippy, lint, test, deny, dylint, dev-*, ci, help.
# Do not define those targets here; add prerequisites (`ci: my-check`) or change
# the settings below instead. Guide to gears.mk: .gears-dna/docs/GEARS_MK.md in
# gears-rust.
#
# Describe a target with the comment right above it: `#` for a primary target,
# `##` for a secondary one. `make help` prints them by section.

# -------- Settings for gears.mk --------

# cargo-gears release; keep in step with [workspace.metadata.dylint] in Cargo.toml
# (`cargo gears lint --pin-dylint` rewrites it) and with CARGO_GEARS_VERSION in CI.
CARGO_GEARS_VERSION := 0.0.10

# VoteHub gears live under gears/<name>/ and gears/methods/; shared crates under libs/.
GEAR_PKG_DIRS := gears,libs

# What `make ci` runs: the gears.mk checks, then VoteHub's repository checks.
GEARS_CI_TARGETS := fmt clippy test deny dylint manifest gears-sync gts-check

# -------- VoteHub settings --------

GTS_VALIDATOR_MIN_VERSION ?= 0.16.1
GTS_VENDORS ?= cf,vh
GTS_PATHS ?= docs gears apps config
# Generated files that quote platform text (gts-ids only; gts-docs still scans them)
GTS_IDS_EXCLUDE ?= docs/api apps/web-mock/src/api/schema.d.ts

APP ?= votehub
ENV ?= dev
SERVER_BIN := target/debug/votehub-server
# Line coverage gate (DESIGN §15, #5448 C7). Raised to 90 with the first business gear.
COVERAGE_MIN ?= 60
WEB_DIRS := $(wildcard apps/web-mock apps/web)
# The two flavours of the launcher. Each has its own server config, sign-in and data:
#   prod   compose.yaml                config/docker.yaml, Keycloak
#   demo   compose.yaml + demo.yaml    config/demo.yaml, switch between the demo users
PROD_COMPOSE := docker compose -f deploy/compose/compose.yaml
DEMO_COMPOSE := $(PROD_COMPOSE) -f deploy/compose/demo.yaml
ENVS := $(shell sed -n 's/^\[apps\.$(APP)\.\([a-z0-9_-]*\)\]$$/\1/p' Gears.toml)

# `make help` lists targets only; `make help-<target>` shows the parameters of one.
help: HELP_PARAMS :=

HELP_PARAMS += ENV COVERAGE_MIN
help.ENV.usage := ENV=<env>
help.ENV.targets := run gears-run gears-build
help.ENV.text = Environment of Gears.toml and config/<env>.yaml to use. Default: $(ENV).
help.ENV.values = $(ENVS)
help.COVERAGE_MIN.usage := COVERAGE_MIN=<percent>
help.COVERAGE_MIN.targets := coverage
help.COVERAGE_MIN.text = Fail coverage under this line coverage. Default: $(COVERAGE_MIN).

# `make help` reads gears.mk with two sections renamed, so that fuzzing is listed with the
# security checks and ci with the tests. gears.mk itself is a copy nobody edits.
GEARS_HELP_MK := target/make/gears.mk
$(GEARS_HELP_MK): .gears-dna/gears.mk votehub.mk
	@mkdir -p $(@D)
	@sed -e 's/^# -* Fuzzing -*$$/# -------- Code security checks --------/' \
		-e 's/^# -* CI -*$$/# -------- Tests --------/' $< > $@
help: $(GEARS_HELP_MK)
help: gears_help_files = $(GEARS_HELP_MK) $(filter-out $(GEARS_MK_FILE),$(MAKEFILE_LIST))

# -------- Setup --------

.PHONY: setup hooks

# Install the tools the targets use (cargo-gears, nextest, deny, dylint, llvm-cov) and the git hooks
setup: install-tools hooks
	$(call print_target_banner)
	rustup component add rustfmt clippy llvm-tools-preview
	@command -v cargo-dylint >/dev/null && command -v dylint-link >/dev/null \
	|| cargo install --locked cargo-dylint dylint-link
	@command -v cargo-llvm-cov >/dev/null || cargo install --locked cargo-llvm-cov
	@command -v gts-validator >/dev/null || cargo install --locked gts-validator --version '>=$(GTS_VALIDATOR_MIN_VERSION)'

## Install the git hooks (commit-msg: sign-off, message format, no AI attribution)
hooks:
	git config core.hooksPath tools/git-hooks
	@echo "hooks installed from tools/git-hooks"

# -------- Repository checks --------

.PHONY: manifest gears-sync gts-docs gts-ids gts-check commit-check

# Validate Gears.toml and the config files it names (cargo gears manifest validate)
manifest:
	$(call print_target_banner)
	cargo gears manifest validate >/dev/null
	@echo "Gears.toml OK"

## Check Gears.toml against apps/votehub-server (deps, linked gears)
gears-sync:
	$(call print_target_banner)
	python3 tools/scripts/check_gears_sync.py

## Validate GTS ids with gears-rust's gts-validator
gts-docs:
	$(call print_target_banner)
	@command -v gts-validator >/dev/null || { echo "gts-validator missing: cargo install gts-validator --version '>=$(GTS_VALIDATOR_MIN_VERSION)'"; exit 1; }
	gts-validator --strict --vendor $(GTS_VENDORS) $(wildcard $(GTS_PATHS))

## Strict check of every gts.* string (catches short and invalid ids)
gts-ids:
	$(call print_target_banner)
	python3 tools/scripts/check_gts_ids.py --vendor $(GTS_VENDORS) $(GTS_IDS_EXCLUDE:%=--exclude %) $(wildcard $(GTS_PATHS)) AGENTS.md

# All GTS checks
gts-check: gts-docs gts-ids

# Check the commits of this branch against AGENTS.md (BASE=origin/main)
commit-check:
	python3 tools/scripts/check_commit_msg.py --range $${BASE:-origin/main}..HEAD

# -------- cargo gears --------

.PHONY: gears-ls gears-run gears-build

## List the system and workspace gears that cargo gears sees
gears-ls:
	cargo gears ls gears --format table

## Generate a server from Gears.toml and run it (cargo gears run; leaves Cargo.toml as it was)
gears-run:
	tools/scripts/cargo-gears.sh run --app $(APP) --env $(ENV)

## Generate a server from Gears.toml and build it (cargo gears build; leaves Cargo.toml as it was)
gears-build:
	tools/scripts/cargo-gears.sh build --app $(APP) --env $(ENV)

# -------- Build, run and end-to-end --------

.PHONY: coverage web-check build run web e2e web-e2e openapi openapi-check all

# Tests with line coverage (cargo-llvm-cov), fails under COVERAGE_MIN %
coverage:
	$(call print_target_banner)
	@command -v cargo-llvm-cov >/dev/null || { echo "cargo-llvm-cov missing: make setup"; exit 1; }
	cargo llvm-cov --workspace --locked --fail-under-lines $(COVERAGE_MIN) \
		--lcov --output-path target/lcov.info
	cargo llvm-cov report --summary-only

## Type-check and lint the frontends, and check their API types against docs/api/openapi.json
web-check:
	$(call print_target_banner)
ifeq ($(WEB_DIRS),)
	@echo "web-check: no frontend, nothing to check"
else
	@for d in $(WEB_DIRS); do (cd $$d && npm ci && npm run check) || exit 1; done
endif

# Build the server (debug)
build:
	$(call print_target_banner)
	cargo build --workspace --locked

# Run the checked-in server with config/<ENV>.yaml
run: build
	$(SERVER_BIN) --config config/$(ENV).yaml

## Run the web UI for development against `make run` (http://localhost:5173, demo sign-in)
web:
	cd apps/web-mock && npm ci && npm run dev

## Browser tests against a freshly started server, without Docker (PW_CHANNEL=chrome uses the installed Chrome)
web-e2e: build
	$(call print_target_banner)
	cd apps/web-mock && npm ci && npm run e2e

# End-to-end tests against a freshly started server (config/e2e.yaml)
e2e: build
	$(call print_target_banner)
	python3 testing/e2e/smoke.py --binary $(SERVER_BIN) --config config/e2e.yaml
	python3 testing/e2e/events.py
	python3 testing/e2e/live.py

## Export the merged OpenAPI document to docs/api/openapi.json (input of the mock UI)
openapi: build
	$(call print_target_banner)
	python3 tools/scripts/export_openapi.py --binary $(SERVER_BIN) --config config/e2e.yaml

## Fail when docs/api/openapi.json differs from what the server serves
openapi-check: build
	$(call print_target_banner)
	python3 tools/scripts/export_openapi.py --binary $(SERVER_BIN) --config config/e2e.yaml --check

# Everything CI runs without Docker: make ci, coverage, web-check, build, e2e, web-e2e
all: ci coverage web-check build e2e web-e2e
	$(call print_target_banner)

# -------- Demo: one UI, switch between users (Docker Compose) --------

.PHONY: demo demo-down demo-logs demo-clean

# Start VoteHub with a user switcher: act as any demo user, no passwords (config/demo.yaml)
# Stops `make prod` first, because both use the same ports; its data stays.
demo:
	$(PROD_COMPOSE) down
	$(DEMO_COMPOSE) up -d --build --wait
	@echo ""
	@echo "  VoteHub web UI      http://localhost:8078  (choose a user; switch in the menu with your name)"
	@echo "  VoteHub API docs    http://localhost:8077/cf/docs"
	@echo "  Mailpit             http://localhost:8075"
	@echo "  Webhook receiver    http://localhost:8074"
	@echo "  OpenBao             http://localhost:8073"
	@echo ""

## Stop the demo (keeps data)
demo-down:
	$(DEMO_COMPOSE) down

## Follow the demo's logs
demo-logs:
	$(DEMO_COMPOSE) logs -f

## Stop the demo and delete its data
demo-clean:
	$(DEMO_COMPOSE) down -v

# -------- Prod: real sign-in, isolated tenants (Docker Compose) --------

.PHONY: prod prod-down prod-logs prod-clean prod-e2e

# Start VoteHub with real sign-in: Keycloak, each user in their own tenant (config/docker.yaml)
# Stops `make demo` first, because both use the same ports; its data stays.
prod:
	$(DEMO_COMPOSE) down
	$(PROD_COMPOSE) up -d --build --wait
	@echo ""
	@echo "  VoteHub web UI      http://localhost:8078  (nb.admin / votehub-demo; more in deploy/compose/README.md)"
	@echo "  VoteHub API docs    http://localhost:8077/cf/docs"
	@echo "  Keycloak sign-in    http://localhost:8076/realms/votehub/account"
	@echo "  Keycloak admin      http://localhost:8076/admin  (admin / see deploy/compose/.env)"
	@echo "  Mailpit             http://localhost:8075"
	@echo "  Webhook receiver    http://localhost:8074"
	@echo "  OpenBao             http://localhost:8073"
	@echo ""

## Stop prod (keeps data)
prod-down:
	$(PROD_COMPOSE) down

## Follow prod's logs
prod-logs:
	$(PROD_COMPOSE) logs -f

## Stop prod and delete its data
prod-clean:
	$(PROD_COMPOSE) down -v

## Browser tests of sign-in, sign-up and mails against a running `make prod`
prod-e2e:
	$(call print_target_banner)
	cd apps/web-mock && npm ci && npm run e2e:launcher
