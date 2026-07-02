# {{project-name}}

This repo's **embedded dev/release automation harness**, following the [cargo-xtask pattern](https://github.com/matklad/cargo-xtask): a workspace member built on demand, invoked only through the repo's justfile as `cargo run -p {{project-name}} -- <verb>`. Recipe bodies stay one-line forwarders; automation logic lives here in Rust, not in shell.

## Why embedded, not installable

The harness belongs to exactly one repo: no install shim, no `install` recipe, so it can never drift out of sync with the repo it automates. If you need a tool on PATH shared across repos, build a standalone CLI instead.

## Layout

- `src/main.rs` — parse argv, dispatch one verb, map errors to a non-zero exit.
- `src/cli.rs` — the clap verb surface; doc comments are the `--help` SSOT.
- `src/verbs/` — one module per verb; each owns its flags and handler.
  - `fmt/` — the `fmt` / `fmt-check` / `fix` implementation: command-plan adapters for rustfmt, clippy, and mdformat.
- `src/task.rs` — labeled command steps, the runner port, and run/check orchestration.
- `src/proc.rs` — child-process helpers and the `RESULT scope=… status=…` contract.
- `tests/cli.rs` — `assert_cmd` arg-surface tests.
- `bootstrap.sh` — the one POSIX-shell seam: installs the Rust toolchain, then `exec`s `cargo run -p {{project-name}} -- bootstrap`. On Windows, run it from Git Bash.

## Wiring it into the host repo

See `justfile.snippet`:

1. Add the crate's directory to the host workspace's root `Cargo.toml` `members`.
2. Paste the one-line forwarder recipes into the host justfile.

## Formatters

`fmt` / `fmt-check` need no setup: both run stable `cargo fmt`, and `fmt-check` also runs clippy. Two repo-root markers opt into more:

- `.rustfmt-nightly` (one line, e.g. `nightly-2025-11-01`) — run rustfmt under that pinned nightly, enabling nightly-only `rustfmt.toml` keys.
- `.mdformat.toml` — also format Markdown with mdformat (provisioned on demand via `uvx`).

## Adding a verb

1. Create `src/verbs/<verb>.rs` with a `run` function (plus a clap `Args` struct if it takes flags).
2. Add a `cli::Command` arm (its doc comment is the `--help` text) and a dispatch line in `main.rs`.
3. Add an arg-surface test in `tests/cli.rs`.

`test` / `up` / `ship` ship as stubs with the full flag surface — keep the flags, replace the noop bodies. Let clap validate the surface (`ValueEnum` for closed choices like `test --scope`, `conflicts_with` for exclusive flags) instead of runtime guards, and route runs through `src/proc.rs`.

## Build & test

```bash
cargo run -p {{project-name}} -- fmt-check # read-only quality gate
cargo test -p {{project-name}}             # arg-surface + unit tests
```
