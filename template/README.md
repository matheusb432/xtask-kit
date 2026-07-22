# {{project-name}} xtask

<!-- TODO: add your project's xtask descs here -->

## Layout

<!-- TODO: adapt to your project's layout -->

- `src/main.rs` — parse argv, dispatch one verb, map errors to a non-zero exit.
- `src/cli.rs` — the clap verb surface.
- `src/verbs/` — one module per verb; each owns its flags and handler.
  - `fmt/` — the `fmt` / `fmt-check` / `fix` implementation: command-plan adapters for rustfmt, clippy, and mdformat.
- `src/task.rs` — labeled command steps, the runner port, and run/check orchestration.
- `src/process.rs` — child-process helpers and the `RESULT scope=… status=…` contract.
- `src/gate.rs` — captured runs: full output to a log file, summary table, extended `RESULT` line.
- `tests/cli.rs` — `assert_cmd` arg-surface tests.
- `bootstrap.sh` — optionally installs the Rust toolchain when Cargo is missing.

## Wiring it into the host repo

See `justfile.snippet`:

1. Add the crate's directory to the host workspace's root `Cargo.toml` `members`.
2. If Cargo is missing, run `sh {{project-name}}/bootstrap.sh` manually.
3. Paste the one-line forwarder recipes into the host justfile.
4. Run `just bootstrap` for repository setup.

## Formatters

<!-- TODO: add your project's fmts here -->

`fmt` / `fmt-check` have default rust fmts and lint checks, change them for your project's equivalent.

## Adding a verb

1. Create `src/verbs/<verb>.rs` with a `run` function
2. Add a `cli::Command` arm (its doc comment is the `--help` text) and a dispatch line in `main.rs`.
3. Add an arg-surface test in `tests/cli.rs`.

## Build & test

```bash
cargo run -p {{project-name}} -- fmt-check # read-only quality gate
cargo test -p {{project-name}}             # arg-surface + unit tests
```

`test` prints a summary and captures full output to `target/xtask/logs/<scope>.log`; `--verbose` streams it live.
