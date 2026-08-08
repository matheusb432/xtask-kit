set shell := ["bash", "-eu", "-o", "pipefail", "-c"]

# Example web application.
mod web 'just/web.justfile'

_default:
    @just --list --unsorted

# Report missing Mise-managed tools without changing the host.
[group('quality')]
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

# Format Markdown and Rust.
[group('quality')]
fmt *args:
    cargo run --quiet -p xtask -- fmt {{ args }}

# Check formatting without modifying files.
[group('quality')]
fmt-check *args:
    cargo run --quiet -p xtask -- fmt-check {{ args }}

# Run repository linters.
[group('quality')]
lint:
    cargo run --quiet -p xtask -- lint

# Run the complete read-only static quality gate.
[group('quality')]
check:
    cargo run --quiet -p xtask -- check

# Apply Clippy fixes, then format.
[group('quality')]
fix *args:
    cargo run --quiet -p xtask -- fix {{ args }}

# Run tests, or use `just test coverage`; coverage defaults to quiet and forwards cargo-llvm-cov arguments.
[group('quality')]
test *args:
    @cargo run --quiet -p xtask -- test {{ args }}

# Run the app stub; -r/--release selects release mode.
[group('development')]
up *args:
    cargo run --quiet -p xtask -- up {{ args }}

# Run the release stub; -f/--force skips the test preflight.
[group('release')]
ship *args:
    cargo run --quiet -p xtask -- ship {{ args }}
