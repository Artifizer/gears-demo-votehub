# VoteHub — developer targets. `make help` lists them.
.DEFAULT_GOAL := help

GTS_VALIDATOR_MIN_VERSION ?= 0.16.1
GTS_VENDORS ?= cf,vh
GTS_PATHS ?= docs gears apps config

CARGO ?= cargo
ENV ?= dev
SERVER_BIN := target/debug/votehub-server
# Line coverage gate (DESIGN §15, #5448 C7). Raised to 90 with the first business gear.
COVERAGE_MIN ?= 60
WEB_DIRS := $(wildcard apps/web-mock apps/web)
COMPOSE := docker compose -f deploy/compose/compose.yaml

.PHONY: help hooks gts-docs gts-ids gts-check commit-check \
	fmt fmt-check clippy gears-sync lint test coverage web-check build run e2e all \
	demo demo-down demo-logs demo-clean

help: ## List targets
	@grep -E '^[a-z-]+:.*## ' $(MAKEFILE_LIST) | awk -F':.*## ' '{printf "  %-14s %s\n", $$1, $$2}'

# -------- Repository rules --------

hooks: ## Install git hooks (commit-msg: sign-off, message format, no AI attribution)
	git config core.hooksPath tools/git-hooks
	@echo "hooks installed from tools/git-hooks"

gts-docs: ## Validate GTS ids with gears-rust's gts-validator (cargo install gts-validator)
	@command -v gts-validator >/dev/null || { echo "gts-validator missing: cargo install gts-validator --version '>=$(GTS_VALIDATOR_MIN_VERSION)'"; exit 1; }
	gts-validator --strict --vendor $(GTS_VENDORS) $(wildcard $(GTS_PATHS))

gts-ids: ## Strict check of every gts.* string (catches short/invalid ids)
	python3 tools/scripts/check_gts_ids.py --vendor $(GTS_VENDORS) $(wildcard $(GTS_PATHS)) AGENTS.md

gts-check: gts-docs gts-ids ## All GTS checks

commit-check: ## Check commits of this branch against AGENTS.md (BASE=origin/main)
	python3 tools/scripts/check_commit_msg.py --range $${BASE:-origin/main}..HEAD

# -------- Rust --------

fmt: ## Format the Rust code
	$(CARGO) fmt --all

fmt-check: ## Check Rust formatting
	$(CARGO) fmt --all --check

clippy: ## Clippy with the workspace lints, warnings as errors
	$(CARGO) clippy --workspace --all-targets --locked -- -D warnings

gears-sync: ## Check Gears.toml against apps/votehub-server (deps, linked gears)
	python3 tools/scripts/check_gears_sync.py

lint: fmt-check clippy gears-sync gts-check ## All static checks

test: ## Unit and integration tests
	$(CARGO) test --workspace --locked

coverage: ## Tests with line coverage (cargo-llvm-cov), fails under COVERAGE_MIN %
	@command -v cargo-llvm-cov >/dev/null || { echo "cargo-llvm-cov missing: cargo install cargo-llvm-cov"; exit 1; }
	$(CARGO) llvm-cov --workspace --locked --fail-under-lines $(COVERAGE_MIN) \
		--lcov --output-path target/lcov.info
	$(CARGO) llvm-cov report --summary-only

web-check: ## Type-check, lint and test the frontends (apps/web-mock from phase 6)
ifeq ($(WEB_DIRS),)
	@echo "web-check: no frontend yet (apps/web-mock arrives in phase 6), nothing to check"
else
	@for d in $(WEB_DIRS); do (cd $$d && npm ci && npm run check) || exit 1; done
endif

build: ## Build the server (debug)
	$(CARGO) build --workspace --locked

run: build ## Run the server with config/$(ENV).yaml (ENV=dev|e2e|docker)
	$(SERVER_BIN) --config config/$(ENV).yaml

e2e: build ## End-to-end tests against a freshly started server (config/e2e.yaml)
	python3 testing/e2e/smoke.py --binary $(SERVER_BIN) --config config/e2e.yaml

all: lint test coverage web-check build e2e ## Everything CI runs

# -------- Desktop launcher (Docker Compose) --------

demo: ## Start the desktop launcher: Postgres, Keycloak, OpenBao, Mailpit, receiver, server
	$(COMPOSE) up -d --build --wait
	@echo ""
	@echo "  VoteHub API docs    http://localhost:8087/cf/docs"
	@echo "  Keycloak sign-in    http://localhost:8180/realms/votehub/account"
	@echo "  Keycloak admin      http://localhost:8180/admin  (admin / see deploy/compose/.env)"
	@echo "  Mailpit             http://localhost:8025"
	@echo "  Webhook receiver    http://localhost:8090"
	@echo "  OpenBao             http://localhost:8200"
	@echo ""

demo-down: ## Stop the desktop launcher (keeps data)
	$(COMPOSE) down

demo-logs: ## Follow the launcher's logs
	$(COMPOSE) logs -f

demo-clean: ## Stop the launcher and delete its data
	$(COMPOSE) down -v
