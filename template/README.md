# {{project-name}}

`{{project-name}}` is this repo's **embedded dev/release automation harness**, following the [cargo-xtask pattern](https://github.com/matklad/cargo-xtask). It is a workspace member built on demand and **never installed** — invoked only through this repo's own justfile as `cargo run -p {{project-name}} -- <verb>`. Recipe bodies stay one-line forwarders; all automation *logic* lives here in Rust, not in shell.

## Why embedded, not installable

An automation harness belongs to exactly one repo: it ships **no install shim and no `install` recipe**, so it can never drift out of sync with the repo it automates. If you need a tool on PATH shared across repos, build a standalone CLI instead.

## Layout

- `Cargo.toml` — lean workspace-member crate, `publish = false`, clap + anyhow (+ `assert_cmd`/`predicates`/`tempfile` dev-deps).
- `src/main.rs` — thin entrypoint: parse argv, dispatch one verb, map any `Err` to a nonzero exit.
- `src/cli.rs` — the clap-derive `Subcommand` verb surface; doc comments are the `--help` SSOT.
- `src/lib/task.rs` — reusable labeled command steps, runner port, and run/check aggregation; imported as `shared::task`.
- `src/lib/host.rs` — reusable host adapters for process execution and repo-root file reads; imported as `shared::host`.
- `src/fmt/` — vendored `fmt` / `fmt-check` / `fix` skeleton with stack-specific command-plan adapters.
  - `rust.rs` / `markdown.rs` — default Rust, Clippy, and mdformat command-plan adapters; swap or edit these for another stack.
  - `rust_sources.rs` — Rust source discovery for template files outside the cargo workspace.
- `src/proc.rs` — shared child-process `run`/`run_in` + the `RESULT scope=… status=…` contract helpers.
- `tests/cli.rs` — `assert_cmd` arg-surface tests.
- `bootstrap.sh` — the one POSIX-shell seam: installs the Rust toolchain, then `exec`s `cargo run -p {{project-name}} -- bootstrap`. On Windows, run it from Git Bash (ships with Git for Windows; `just` uses it automatically).

## Wiring it into the host repo

See `justfile.snippet`:

1. Add the crate's directory to the host workspace's root `Cargo.toml` `members`.
2. Add the one-line forwarder recipes (`bootstrap`, `fmt`, `test`, `up`, `ship`, …) to the host justfile.

## Formatter prerequisites

The default `src/fmt/` adapters assume the host repo has a `rustfmt.toml` and a `.rustfmt-nightly` marker file (one line: the pinned nightly, e.g. `nightly-2025-11-01`) at its root, and `uvx` on PATH for mdformat. Missing pieces fail loud, not silent — either add the files or swap the adapters for your stack.

## Adding a verb

Add an arm to `cli::Command` (its doc comment is the `--help` text), a handler, and an arg-surface test. The `test`/`up`/`ship` arms ship as stubs (noop bodies + `TODO`) so the canonical verb surface is present from the start — keep their flags, replace the bodies. Express mutually-exclusive flags with clap's `conflicts_with` (see `test`'s `--e2e`/`--all`), not a runtime guard. Route captured runs through `src/proc.rs`.

The shipped `src/fmt/` is intentionally a skeleton. Keep the generic task and host modules stable, then edit or replace the concrete adapters to match the host repo's stack.

## Build & test

```bash
cargo run -p {{project-name}} -- fmt-check # run the standard read-only quality gate
cargo run -p {{project-name}} -- test      # run a verb (stub until you wire the real runner)
cargo test -p {{project-name}}             # arg-surface + unit tests
```
