# yked — the commands this project runs, written down.

CARGO ?= cargo
BINARY := bin/yked
ARGS ?=
PREFIX ?= $(HOME)/.local
INSTALL_DIR ?= $(PREFIX)/bin
# comma-separated cargo features; empty means the default set
FEATURES ?=
FEATURE_FLAGS := $(if $(FEATURES),--no-default-features --features $(FEATURES),)
# the version --version prints comes from git, so a build can be named later
VERSION ?= $(shell git describe --tags --always --dirty 2>/dev/null || echo dev)
export YKED_VERSION := $(VERSION)

TARGETS := aarch64-apple-darwin aarch64-unknown-linux-musl x86_64-unknown-linux-musl
# how `make release` builds: zig links every target from one machine; CI builds each binary
# natively on its own platform instead (RELEASE_BUILD=build)
RELEASE_BUILD ?= zigbuild

.PHONY: all setup build lint test check check-features scan deny cover fmt run install uninstall release bloat clean tutorial tutorial-keys grammars grammars-test grammars-outdated grammars-bump

all: build check

# one-time tools: release targets, zig for cross-linking, cargo helpers
setup:
	rustup component add clippy rustfmt
	rustup target add $(TARGETS)
	command -v zig >/dev/null || brew install zig
	$(CARGO) install --locked cargo-zigbuild cargo-hack cargo-bloat cargo-llvm-cov cargo-deny

build:
	$(CARGO) build --release $(FEATURE_FLAGS)
	@mkdir -p bin
	cp target/release/yked $(BINARY)

lint:
	$(CARGO) fmt --check
	$(CARGO) clippy --all-targets $(FEATURE_FLAGS) -- -D warnings

test:
	$(CARGO) test $(FEATURE_FLAGS)

check: lint test

# every feature on its own, so feature-off builds never rot
check-features:
	$(CARGO) hack check --each-feature --no-dev-deps

# known vulnerabilities in the dependencies (Cargo.lock), with trivy (https://trivy.dev) run
# in Docker at a pinned version; its vulnerability database is kept in a Docker volume between
# runs. Fails on any it finds; SEVERITY=HIGH,CRITICAL narrows it.
TRIVY_IMAGE ?= aquasec/trivy:0.77.0
SEVERITY ?= UNKNOWN,LOW,MEDIUM,HIGH,CRITICAL
scan:
	docker run --rm -v "$(CURDIR):/src:ro" -v yked-trivy-cache:/root/.cache/trivy $(TRIVY_IMAGE) \
		fs --scanners vuln --severity $(SEVERITY) --exit-code 1 --skip-dirs target,grammars,dist,bin /src

# what the dependencies may be (deny.toml): no known advisories, permissive licences, crates.io
# only; CI runs it weekly and on every change to them
deny:
	$(CARGO) deny check

cover:
	$(CARGO) llvm-cov --summary-only

fmt:
	$(CARGO) fmt

# packs the grammars in grammars/grammars.toml into grammars/ (docs/compressed-grammars.md);
# GRAMMAR=nim packs one. Only after changing the lock file: builds use what is committed.
GRAMMAR ?=
grammars: grammars-test
	python3 -I -B tools/grammars/pack.py $(GRAMMAR)

grammars-test:
	python3 -I -B -m unittest discover -s tools/grammars

# which grammars have newer versions: nvim-treesitter's pins (what LazyVim uses) and each
# repository's newest commit; only reports (network and git)
grammars-outdated:
	python3 -I -B tools/grammars/outdated.py

# moves the grammars (GRAMMAR=nim: one) to nvim-treesitter's pins in the lock file; then
# `make grammars` and `make check`
grammars-bump:
	python3 -I -B tools/grammars/outdated.py --bump $(GRAMMAR)

# the key tutorial, opened in the browser; ticks are kept in tutorial/progress.json (not in
# git); TUTORIAL_PORT picks another port
TUTORIAL_PORT ?= 8765
tutorial:
	python3 tutorial/serve.py $(TUTORIAL_PORT)

# writes tutorial/keys.js again from the help (src/help.rs)
tutorial-keys:
	YKED_WRITE_TUTORIAL=1 $(CARGO) test -q the_tutorial_lists_every_help_entry

run: build
	./$(BINARY) $(ARGS)

install: build
	install -d "$(INSTALL_DIR)"
	install -m 0755 $(BINARY) "$(INSTALL_DIR)/yked"
	@echo "installed $(INSTALL_DIR)/yked (version $(VERSION)); make sure $(INSTALL_DIR) is on PATH; settings land in ~/.yked on the first run"

# make uninstall PURGE=1 also removes ~/.yked (settings, undo history, crash recovery, recent files)
uninstall:
	rm -f "$(INSTALL_DIR)/yked"
	@if [ "$(PURGE)" = 1 ]; then rm -rf "$${YKED_HOME:-$(HOME)/.yked}"; echo "removed $(INSTALL_DIR)/yked and ~/.yked"; else echo "removed $(INSTALL_DIR)/yked; ~/.yked kept (PURGE=1 removes it)"; fi

# release cross-builds the binaries one tagged version ships as; zig links every target,
# so it runs the same on a Mac and on Linux
release:
	@mkdir -p dist
	@for target in $(TARGETS); do \
		echo "building $$target"; \
		$(CARGO) $(RELEASE_BUILD) --release --target $$target $(FEATURE_FLAGS) || exit 1; \
		cp target/$$target/release/yked dist/yked-$$target-$(VERSION); \
	done
	@ls -lh dist

# what takes space in the release binary
bloat:
	$(CARGO) bloat --release --crates $(FEATURE_FLAGS) -n 20

clean:
	$(CARGO) clean
	rm -rf bin dist
