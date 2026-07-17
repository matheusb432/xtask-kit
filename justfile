set shell := ["bash", "-eu", "-o", "pipefail", "-c"]
export CARGO_BUILD_BUILD_DIR := "target/build"

_default:
    @just --list --unsorted

# Set up the repository after Rust is installed. Without Cargo: `sh xtask/bootstrap.sh`.
[group('setup')]
bootstrap *args:
    cargo run --quiet -p xtask -- bootstrap {{ args }}

# Format Markdown and Rust.
[group('quality')]
fmt *args:
    cargo run --quiet -p xtask -- fmt {{ args }}

# Check formatting and Clippy.
[group('quality')]
fmt-check *args:
    cargo run --quiet -p xtask -- fmt-check {{ args }}

# Apply Clippy fixes, then format.
[group('quality')]
fix *args:
    cargo run --quiet -p xtask -- fix {{ args }}

# Run tests; supports --verbose, --scope unit|e2e|all, --e2e, and --all.
[group('quality')]
test *args:
    cargo run --quiet -p xtask -- test {{ args }}

# Run the app stub; -r/--release selects release mode.
[group('development')]
up *args:
    cargo run --quiet -p xtask -- up {{ args }}

# Run the release stub; -f/--force skips the test preflight.
[group('release')]
ship *args:
    cargo run --quiet -p xtask -- ship {{ args }}
