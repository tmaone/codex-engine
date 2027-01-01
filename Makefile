# codex-engine — the build pipeline (a make front over cargo; see BUILDING.md).
# One place for the gates CI runs, the between-orders clean, and the housekeeping.
.DEFAULT_GOAL := help
SHELL := /bin/bash
CARGO ?= cargo
PYTHON ?= python3

.PHONY: help doctor fmt fmt-check lint test test-pkg build release doc docs-build docs-check seeds guard bench size clean clean-stale clean-gc distclean audit check ci

help: ## list targets
	@awk 'BEGIN {FS = ":.*## "; printf "codex-engine targets:\n"} /^[a-zA-Z0-9_-]+:.*## / {printf "  \033[36m%-12s\033[0m %s\n", $$1, $$2}' $(MAKEFILE_LIST)

doctor: ## toolchain and tools present (MSRV from Cargo.toml)
	@rustc --version; $(CARGO) --version; $(PYTHON) --version
	@$(CARGO) fmt --version >/dev/null 2>&1 && echo "rustfmt: ok" || echo "rustfmt: MISSING (rustup component add rustfmt)"
	@$(CARGO) clippy --version >/dev/null 2>&1 && echo "clippy: ok" || echo "clippy: MISSING (rustup component add clippy)"
	@$(CARGO) deny --version >/dev/null 2>&1 && echo "cargo-deny: ok" || echo "cargo-deny: not installed (optional: cargo install cargo-deny)"

fmt: ## cargo fmt --all
	$(CARGO) fmt --all

fmt-check: ## cargo fmt --all -- --check
	$(CARGO) fmt --all -- --check

lint: ## cargo clippy --workspace --all-targets -- -D warnings
	$(CARGO) clippy --workspace --all-targets -- -D warnings

test: ## cargo test --workspace --no-fail-fast
	$(CARGO) test --workspace --no-fail-fast

test-pkg: ## cargo test -p <crate>   (make test-pkg PKG=codex-vfs)
	@test -n "$(PKG)" || (echo "usage: make test-pkg PKG=<crate>"; exit 2)
	$(CARGO) test -p $(PKG)

build: ## cargo build --workspace (debug)
	$(CARGO) build --workspace

release: ## cargo build --workspace --release
	$(CARGO) build --workspace --release

doc: ## rustdoc for the workspace (no deps)
	$(CARGO) doc --workspace --no-deps

docs-build: ## rebuild the generated docs views (edition, index)
	$(PYTHON) tools/docs/build.py

docs-check: docs-build ## the generated views are in sync (check.py + git diff)
	$(PYTHON) tools/docs/check.py
	@git diff --quiet -- docs/implementation/spec/edition.md docs/implementation/spec/sections/00-contents.md docs/implementation/index || (echo "generated docs differ from the committed build: commit the rebuild"; exit 1)

seeds: ## seed reproducibility checks (as CI runs them)
	$(PYTHON) harvest/seed/build_types.py --check
	$(PYTHON) harvest/seed/build_pkg_seed.py --check

guard: ## the surface guards (cargo tree checks; same script CI runs)
	bash tools/guard/surface.sh

bench: ## compile the benches and check the startup bench
	$(CARGO) bench --workspace --no-run
	@test -f benches/startup_bench.py && $(PYTHON) benches/startup_bench.py --help >/dev/null 2>&1 || true

size: ## report target/ size (biggest directories)
	$(PYTHON) tools/prune_target.py

clean: ## between-orders clean: gc + stale; full cargo clean only above the 40 GiB cap
	$(PYTHON) tools/prune_target.py --auto --max-gb 40

clean-stale: ## drop the incremental caches only
	$(PYTHON) tools/prune_target.py --stale

clean-gc: ## keep the newest 2 fingerprint dirs per crate, drop the rest
	$(PYTHON) tools/prune_target.py --gc --keep 2

distclean: ## cargo clean (everything; next build from scratch)
	$(PYTHON) tools/prune_target.py --clean

audit: ## licence + advisory check (cargo-deny / cargo-audit, when installed)
	@if $(CARGO) deny --version >/dev/null 2>&1; then $(CARGO) deny check; else echo "cargo-deny not installed (optional): cargo install cargo-deny"; fi
	@if $(CARGO) audit --version >/dev/null 2>&1; then $(CARGO) audit; else echo "cargo-audit not installed (optional): cargo install cargo-audit"; fi

check: fmt-check lint test ## the gate: fmt + clippy + tests

ci: check guard seeds docs-check build ## everything CI runs (ci.yml) plus the docs/seeds checks
