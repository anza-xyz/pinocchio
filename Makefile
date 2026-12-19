RUST_TOOLCHAIN_STABLE := $(shell awk -F '"' '/^channel =/ {print $$2}' rust-toolchain.toml)
RUST_TOOLCHAIN_MINIMUM := $(shell awk -F '"' '/^rust-version =/ {print $$2}' Cargo.toml)
RUST_TOOLCHAIN_NIGHTLY = nightly-2026-07-16
CARGO_BUILD_SBF = 4.6.0

stable = +${RUST_TOOLCHAIN_STABLE}
nightly = +${RUST_TOOLCHAIN_NIGHTLY}

# This is a bit tricky -- findstring returns the found string, so we're looking
# for "directory-", returning that, and replacing "-" with "/" to change the
# first "-" to a "/". But if it isn't found, we replace "" with "", which works
# in the case where there is no subdirectory.
pattern-dir = $(firstword $(subst -, ,$1))
find-pattern-dir = $(findstring $(call pattern-dir,$1)-,$1)
make-path = $(subst $(call find-pattern-dir,$1),$(subst -,/,$(call find-pattern-dir,$1)),$1)

audit:
	cargo audit $(ARGS)

build-doc-%:
	RUSTDOCFLAGS="--cfg docsrs -D warnings" cargo $(nightly) doc --all-features --no-deps --manifest-path $(call make-path,$*)/Cargo.toml $(ARGS)

build-sbf-%:
	cargo build-sbf --manifest-path $(call make-path,$*)/Cargo.toml $(ARGS) -- --all-targets --all-features

cargo-build-sbf:
	@echo ${CARGO_BUILD_SBF}

clippy-%:
	cargo $(nightly) clippy --manifest-path $(call make-path,$*)/Cargo.toml \
	  --all-targets \
	  --all-features \
		-- \
		--deny=warnings \
		--deny=clippy::default_trait_access \
		--deny=clippy::manual_let_else \
		--deny=clippy::used_underscore_binding $(ARGS)

format:
	cargo $(nightly) fmt --all $(ARGS)

format-check-%:
	cargo $(nightly) fmt --check --manifest-path $(call make-path,$*)/Cargo.toml $(ARGS)

minimal-versions-check-%:
	RUSTFLAGS='-D warnings' cargo $(nightly) minimal-versions check --direct --manifest-path $(call make-path,$*)/Cargo.toml

miri:
	cargo $(nightly) miri test $(ARGS)

msrv-check-%:
	@manifest_path="$(call make-path,$*)/Cargo.toml" && \
	minimum_version=$$(awk -F '"' '/^rust-version = "/ {print $$2; exit}' "$$manifest_path") && \
	minimum_version="$${minimum_version:-$(RUST_TOOLCHAIN_MINIMUM)}" && \
	set -x && \
	cargo "+$$minimum_version" check --manifest-path "$$manifest_path" $(ARGS)

powerset-%:
	cargo $(nightly) hack check --feature-powerset --all-targets --manifest-path $(call make-path,$*)/Cargo.toml $(ARGS)

rust-toolchain-nightly:
	@echo ${RUST_TOOLCHAIN_NIGHTLY}

rust-toolchain-stable:
	@echo ${RUST_TOOLCHAIN_STABLE}

semver-check-%:
	cargo semver-checks --manifest-path $(call make-path,$*)/Cargo.toml $(ARGS)

solana-cli-version:
	@echo ${SOLANA_CLI_VERSION}

sort-check:
	cargo $(nightly) sort --workspace --check $(ARGS)

sort-%:
	cargo $(nightly) sort $(ARGS) $(call make-path,$*)/Cargo.toml

spellcheck:
	cargo spellcheck -j1 --code 1 $(ARGS)

test-doc-%:
	cargo $(nightly) test --doc --all-features --manifest-path $(call make-path,$*)/Cargo.toml $(ARGS)

test-%:
	cargo $(stable) test --all-features --manifest-path $(call make-path,$*)/Cargo.toml $(ARGS)
