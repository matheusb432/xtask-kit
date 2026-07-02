set shell := ["bash", "-eu", "-o", "pipefail", "-c"]

mod? md 'just/md.justfile'

_default:
    @just --list --unsorted

# E2E gate: expansion smoke, fresh-host journey, and bootstrap.sh bare-box sandbox (see e2e/).
[group('quality')]
test *args:
    cargo test --manifest-path e2e/Cargo.toml --quiet {{ args }}
    @echo "RESULT scope=test status=PASS"

# Apply Markdown formatting in place (md module synced from shared tooling).
[group('quality')]
fmt:
    just md fmt

# Read-only quality gate: Markdown formatting drift.
[group('quality')]
fmt-check:
    just md fmt-check
