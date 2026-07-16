set shell := ["bash", "-eu", "-o", "pipefail", "-c"]

mod? md 'just/md.justfile'
mod? rust 'just/rust.justfile'

_default:
    @just --list --unsorted

# E2E gate: expansion smoke, fresh-host journey, and bootstrap.sh bare-box sandbox (see e2e/).
[group('quality')]
test *args:
    cargo test --manifest-path e2e/Cargo.toml --quiet {{ args }}
    @echo "RESULT scope=test status=PASS"

# Apply every formatter (Markdown + Rust) in place.
[group('quality')]
fmt:
    just md fmt
    just rust fmt

# Read-only quality gate: Markdown/Rust formatting and Clippy with warnings denied.
[group('quality')]
fmt-check:
    just md fmt-check
    just rust fmt-check
