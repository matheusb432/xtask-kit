set shell := ["bash", "-eu", "-o", "pipefail", "-c"]

_default:
    @just --list --unsorted

# Report missing Mise-managed tools without changing the host.
[group('setup')]
doctor:
    @mise ls --local --missing --locked --no-header

# Provision system packages and development tools with Mise.
[group('setup')]
bootstrap *args:
    mise bootstrap --yes {{ args }}

# Fetch the Rust dependencies for this checkout.
[group('setup')]
setup *args:
    cargo fetch {{ args }}

# Format workspace and template Rust sources.
[group('quality')]
fmt:
    cargo fmt --all
    "$RUSTFMT" --edition 2024 template/src/*.rs template/src/verbs/*.rs

# Check formatting without modifying files.
[group('quality')]
fmt-check:
    cargo fmt --all --check
    "$RUSTFMT" --check --edition 2024 template/src/*.rs template/src/verbs/*.rs

# Run repository linters.
[group('quality')]
lint:
    cargo clippy --workspace --all-targets -- -D warnings

# Run the complete read-only static quality gate.
[group('quality')]
check: fmt-check lint

# Apply Clippy fixes, then format.
[group('quality')]
fix *args:
    cargo clippy --fix --workspace --all-targets --allow-dirty {{ args }}
    just fmt

# Run tests, or use `just test coverage`; coverage defaults to quiet and forwards cargo-llvm-cov arguments.
[group('quality')]
test *args:
    @cargo run --quiet -p xtask -- test {{ args }}

# Run the Actix Web example; -r/--release selects release mode.
[group('development')]
up *args:
    cargo run --quiet -p xtask -- up {{ args }}

# Test and build release artifacts; -f/--force skips the test preflight.
[group('release')]
ship *args:
    cargo run --quiet -p xtask -- ship {{ args }}
