# Rust formatting (rustfmt on the pinned nightly — rustfmt.toml uses nightly-only keys).
# Covers the e2e harness crate and the cargo-generate template body (template/*.rs is not a
# workspace member, so cargo fmt can't reach it — rustfmt runs over the git-tracked files directly).
set shell := ["bash", "-eu", "-o", "pipefail", "-c"]
set working-directory := '..'

# Format all Rust in place.
fmt: (_rust "")

# Verify Rust formatting; non-zero on drift.
fmt-check: (_rust "--check")
    cargo clippy --workspace --all-targets -- -D warnings

_rust flags:
    cargo +"$(cat .rustfmt-nightly)" fmt --manifest-path e2e/Cargo.toml {{ flags }}
    git ls-files -z -- 'template/**/*.rs' | xargs -0 -r rustup run "$(cat .rustfmt-nightly)" rustfmt {{ flags }}
