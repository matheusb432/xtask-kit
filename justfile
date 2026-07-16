set shell := ["bash", "-eu", "-o", "pipefail", "-c"]

_default:
    @just --list --unsorted

# Run repository setup after Rust is installed. Without Cargo: `sh xtask/bootstrap.sh`.
[group('setup')]
bootstrap *args:
    cargo run --quiet -p xtask -- bootstrap {{ args }}

# Apply Markdown and Rust formatting in place.
[group('quality')]
fmt *args:
    cargo run --quiet -p xtask -- fmt {{ args }}

# Check Markdown/Rust formatting and Clippy with warnings denied.
[group('quality')]
fmt-check *args:
    cargo run --quiet -p xtask -- fmt-check {{ args }}

# Apply Clippy fixes, then format the repository.
[group('quality')]
fix *args:
    cargo run --quiet -p xtask -- fix {{ args }}

# Run tests. Defaults to all; --scope unit|e2e|all, --e2e/--all, and --verbose are supported.
[group('quality')]
test *args:
    cargo run --quiet -p xtask -- test {{ args }}

# Run the app/service stub. -r/--release selects the optimized profile.
[group('development')]
up *args:
    cargo run --quiet -p xtask -- up {{ args }}

# Run full tests, then the release stub; -f/--force skips the test preflight.
[group('release')]
ship *args:
    cargo run --quiet -p xtask -- ship {{ args }}
