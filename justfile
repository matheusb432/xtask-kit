set shell := ["bash", "-eu", "-o", "pipefail", "-c"]

mod? md 'just/md.justfile'

_default:
    @just --list --unsorted

# Expansion smoke test: generate template/ into a temp dir, assert substitution, run the generated crate's tests.
[group('quality')]
test:
    #!/usr/bin/env bash
    set -euo pipefail
    lb='{' rb='}'
    tmp="$(mktemp -d)"
    trap 'rm -rf "$tmp"' EXIT
    cargo generate --path "{{ justfile_directory() }}" template --name smoke --vcs none --destination "$tmp"
    grep -q 'name = "smoke"' "$tmp/smoke/Cargo.toml"
    if grep -R -l 'project-name' "$tmp/smoke"; then echo "unexpanded Liquid placeholder leaked" >&2; exit 1; fi
    if grep -R -l '__crate__' "$tmp/smoke"; then echo "legacy __crate__ token leaked" >&2; exit 1; fi
    grep -qF "${lb}${lb} args ${rb}${rb}" "$tmp/smoke/justfile.snippet"
    if grep -q 'doctor' "$tmp/smoke/justfile.snippet"; then echo "doctor recipe leaked into snippet" >&2; exit 1; fi
    test ! -e "$tmp/smoke/doctor.toml"
    test ! -e "$tmp/smoke/cargo-generate.toml"
    cargo test --manifest-path "$tmp/smoke/Cargo.toml" --quiet
    echo "RESULT scope=test status=PASS"

# Apply Markdown formatting in place (md module synced from shared tooling).
[group('quality')]
fmt:
    just md fmt

# Read-only quality gate: Markdown formatting drift.
[group('quality')]
fmt-check:
    just md fmt-check
