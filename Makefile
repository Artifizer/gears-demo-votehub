# VoteHub — developer targets. `make help` lists them.
.DEFAULT_GOAL := help

GTS_VALIDATOR_MIN_VERSION ?= 0.16.1
GTS_VENDORS ?= cf,vh
GTS_PATHS ?= docs gears apps config

.PHONY: help hooks gts-docs gts-ids gts-check commit-check

help: ## List targets
	@grep -E '^[a-z-]+:.*## ' $(MAKEFILE_LIST) | awk -F':.*## ' '{printf "  %-14s %s\n", $$1, $$2}'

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
