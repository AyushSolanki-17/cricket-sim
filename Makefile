# Shortcuts for the commands in AGENTS.md. Run `make` or `make help` to list them.
# cargo is not on PATH in non-login shells, so ~/.cargo/bin is added here.

export PATH := $(HOME)/.cargo/bin:$(PATH)

.DEFAULT_GOAL := help
.PHONY: help install engine-build engine-test engine-check-types engine-cargo-test \
        web-dev web-build web-check web-test-e2e kb-build kb-check check

help: ## List the available targets
	@grep -E '^[a-zA-Z_-]+:.*## ' $(MAKEFILE_LIST) | \
		awk -F ':.*## ' '{printf "  %-20s %s\n", $$1, $$2}'

install: ## Install the workspace dependencies
	pnpm install

engine-build: ## Regenerate Rust types, build WASM and compile the TypeScript clients
	pnpm engine:build

engine-test: ## Run the TypeScript engine package tests
	pnpm engine:test

engine-check-types: ## Check that the generated types are up to date
	pnpm engine:check-types

engine-cargo-test: ## Run the Rust engine tests in release mode
	cargo test --release --manifest-path engine/Cargo.toml

web-dev: ## Start the web app
	pnpm web:dev

web-build: ## Check the production bundle
	pnpm web:build

web-check: ## Run web lint, type checks and unit tests
	pnpm web:check

web-test-e2e: ## Run the browser tests against a running local server
	pnpm web:test:e2e

kb-build: ## Rebuild the knowledge base catalog
	pnpm kb:build

kb-check: ## Check the knowledge base
	pnpm kb:check

check: engine-build engine-test engine-cargo-test web-check kb-build kb-check ## Run the checks that cover most changes
