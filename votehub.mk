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
GEARS_CI_TARGETS := fmt clippy test deny dylint manifest gears-sync gts-check demo-data-check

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
# The three setups of deploy/compose. Each has its own users, sign-in, data and ports:
#   demo-switch     demo users, switch between them without passwords    8053-8058
#   demo-accounts   demo users who sign in through Keycloak              8063-8068
#   prod            no users, generated passwords, Keycloak              8073-8078
COMPOSE_DIR := deploy/compose
SWITCH_COMPOSE := docker compose --env-file $(COMPOSE_DIR)/demo-switch.env -f $(COMPOSE_DIR)/compose.yaml -f $(COMPOSE_DIR)/demo-switch.yaml
ACCOUNTS_COMPOSE := docker compose --env-file $(COMPOSE_DIR)/demo-accounts.env -f $(COMPOSE_DIR)/compose.yaml -f $(COMPOSE_DIR)/demo-accounts.yaml
PROD_COMPOSE := docker compose --env-file $(COMPOSE_DIR)/.env.prod -f $(COMPOSE_DIR)/compose.yaml
# While it exists in the server's container, the Results Engine is stopped (demos only).
ENGINE_STOP_FILE := /tmp/results-engine.stop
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

.PHONY: manifest gears-sync gts-docs gts-ids gts-check commit-check demo-data demo-data-check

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

## Generate the people, elections and ballots of the demos (config/demo-world.json)
demo-data:
	python3 tools/scripts/generate_demo_data.py

## Fail when config/demo-world.json is not what `make demo-data` writes
demo-data-check:
	$(call print_target_banner)
	python3 tools/scripts/generate_demo_data.py --check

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

.PHONY: coverage web-check build run web e2e web-e2e load openapi openapi-check all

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
	python3 testing/e2e/leaks.py
	python3 testing/e2e/scenario.py

## 10,000 voters in one election, on PostgreSQL in Docker (VH-NFR-PERF-001, -002)
load:
	$(call print_target_banner)
	cargo build --release --locked -p votehub-server
	python3 testing/e2e/load.py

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

# -------- Demo: switch between users (Docker Compose) --------

.PHONY: demo-switch demo-switch-down demo-switch-logs demo-switch-clean
.PHONY: demo-switch-engine-stop demo-switch-engine-start demo-switch-scenario

# Demo with a user switcher: act as any demo user, no passwords (http://localhost:8058)
demo-switch:
	$(SWITCH_COMPOSE) up -d --build --wait
	@echo ""
	@echo "  VoteHub web UI      http://localhost:8058  (choose a user; switch in the menu with your name)"
	@echo "  VoteHub API docs    http://localhost:8057/cf/docs"
	@echo "  Mailpit             http://localhost:8055"
	@echo "  Webhook receiver    http://localhost:8054"
	@echo "  OpenBao             http://localhost:8053"
	@echo ""

## Stop the demo (keeps data)
demo-switch-down:
	$(SWITCH_COMPOSE) down

## Follow the demo's logs
demo-switch-logs:
	$(SWITCH_COMPOSE) logs -f

## Stop the demo and delete its data
demo-switch-clean:
	$(SWITCH_COMPOSE) down -v

## Stop the Results Engine of a running `make demo-switch`; voting goes on (docs/DEMO.md)
demo-switch-engine-stop:
	$(SWITCH_COMPOSE) exec -T server touch $(ENGINE_STOP_FILE)
	@echo "The Results Engine is stopped. Vote, then: make demo-switch-engine-start"

## Start it again: it catches up without counting twice
demo-switch-engine-start:
	$(SWITCH_COMPOSE) exec -T server rm -f $(ENGINE_STOP_FILE)

## Run the demo scenario against a running `make demo-switch`
demo-switch-scenario:
	$(call print_target_banner)
	python3 testing/e2e/scenario.py --web http://localhost:8058 --receiver http://localhost:8054 \
		--receiver-inside http://receiver:8074 --engine "$(SWITCH_COMPOSE) exec -T server" --stop-file $(ENGINE_STOP_FILE)

# -------- Demo: users with accounts (Docker Compose) --------

.PHONY: demo-accounts demo-accounts-down demo-accounts-logs demo-accounts-clean demo-accounts-reset-password demo-accounts-e2e
.PHONY: demo-accounts-engine-stop demo-accounts-engine-start demo-accounts-scenario

# Demo with real sign-in: every demo user has an account and a password (http://localhost:8068)
demo-accounts:
	$(ACCOUNTS_COMPOSE) up -d --build --wait
	@$(COMPOSE_DIR)/social-sign-in.sh $(ACCOUNTS_COMPOSE)
	@echo ""
	@echo "  VoteHub web UI      http://localhost:8068  (nb.admin / votehub-demo; more users in README.md)"
	@echo "  VoteHub API docs    http://localhost:8067/cf/docs"
	@echo "  Keycloak admin      http://localhost:8066/admin  (admin / admin-local)"
	@echo "  Mailpit             http://localhost:8065"
	@echo "  Webhook receiver    http://localhost:8064"
	@echo "  OpenBao             http://localhost:8063"
	@echo ""

## Stop the demo (keeps data)
demo-accounts-down:
	$(ACCOUNTS_COMPOSE) down

## Follow the demo's logs
demo-accounts-logs:
	$(ACCOUNTS_COMPOSE) logs -f

## Stop the demo and delete its data
demo-accounts-clean:
	$(ACCOUNTS_COMPOSE) down -v

## Give platform.admin of the demo a new one-time password
demo-accounts-reset-password:
	@$(COMPOSE_DIR)/platform-admin.sh reset-password http://localhost:8068 $(ACCOUNTS_COMPOSE)

## Browser tests of sign-in, sign-up and mails against a running `make demo-accounts`
demo-accounts-e2e:
	$(call print_target_banner)
	cd apps/web-mock && npm ci && npm run e2e:launcher

## Stop the Results Engine of a running `make demo-accounts`; voting goes on (docs/DEMO.md)
demo-accounts-engine-stop:
	$(ACCOUNTS_COMPOSE) exec -T server touch $(ENGINE_STOP_FILE)
	@echo "The Results Engine is stopped. Vote, then: make demo-accounts-engine-start"

## Start it again: it catches up without counting twice
demo-accounts-engine-start:
	$(ACCOUNTS_COMPOSE) exec -T server rm -f $(ENGINE_STOP_FILE)

## Run the demo scenario against a running `make demo-accounts`
demo-accounts-scenario:
	$(call print_target_banner)
	python3 testing/e2e/scenario.py --web http://localhost:8068 --receiver http://localhost:8064 \
		--receiver-inside http://receiver:8074 --engine "$(ACCOUNTS_COMPOSE) exec -T server" --stop-file $(ENGINE_STOP_FILE)

# -------- Kubernetes (Helm chart on kind) --------

.PHONY: helm-check kind-up kind-scenario kind-logs kind-down

HELM_CHART := deploy/helm/votehub

## Lint the Helm chart and render it for each kind of sign-in and behind an ingress
helm-check:
	$(call print_target_banner)
	helm lint --quiet $(HELM_CHART) -f $(HELM_CHART)/ci/kind-values.yaml
	helm template votehub $(HELM_CHART) -f $(HELM_CHART)/ci/kind-values.yaml > /dev/null
	helm template votehub $(HELM_CHART) -f $(HELM_CHART)/ci/kind-values.yaml --set signIn=demo > /dev/null
	helm template votehub $(HELM_CHART) -f $(HELM_CHART)/ci/kind-values.yaml --set ingress.enabled=true \
		--set webUrl=https://votehub.example.com --set keycloakUrl=https://votehub.example.com > /dev/null

## Install the Helm chart on a local kind cluster (needs Docker, kind, helm, kubectl)
kind-up:
	tools/scripts/kind.sh up

## Run the demo scenario against `make kind-up`
kind-scenario:
	tools/scripts/kind.sh scenario

## Show what the pods of `make kind-up` say
kind-logs:
	tools/scripts/kind.sh logs

## Delete the kind cluster and everything in it
kind-down:
	tools/scripts/kind.sh down

# -------- Prod: no users, generated passwords (Docker Compose) --------

.PHONY: prod prod-env prod-down prod-logs prod-clean prod-admin prod-reset-password

# VoteHub without demo users or known passwords; register its administrator with prod-admin
prod: prod-env
	$(PROD_COMPOSE) up -d --build --wait
	@$(COMPOSE_DIR)/social-sign-in.sh $(PROD_COMPOSE)
	@echo ""
	@echo "  VoteHub web UI      http://localhost:8078"
	@echo "  Keycloak admin      http://localhost:8076/admin  (admin / KEYCLOAK_ADMIN_PASSWORD in $(COMPOSE_DIR)/.env.prod)"
	@echo "  Mailpit             http://localhost:8075"
	@echo ""
	@echo "  First start: run 'make prod-admin' to register the platform administrator."
	@echo ""

## Create prod's settings with generated passwords (deploy/compose/.env.prod), without starting it
prod-env:
	@$(COMPOSE_DIR)/prod-env.sh

# Register prod's platform administrator, or hand the account to someone else
prod-admin: prod-env
	@$(COMPOSE_DIR)/platform-admin.sh register http://localhost:8078 $(PROD_COMPOSE)

## Give prod's platform administrator a new one-time password
prod-reset-password: prod-env
	@$(COMPOSE_DIR)/platform-admin.sh reset-password http://localhost:8078 $(PROD_COMPOSE)

## Stop prod (keeps data)
prod-down: prod-env
	$(PROD_COMPOSE) down

## Follow prod's logs
prod-logs: prod-env
	$(PROD_COMPOSE) logs -f

## Stop prod and delete its data
prod-clean: prod-env
	$(PROD_COMPOSE) down -v
