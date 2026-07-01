//! Command-line surface for `{{project-name}}`. clap derives `--help` from these doc comments,
//! so they are the single source of truth for the verb documentation. Add each
//! new automation verb here as a `Command` arm; let clap validate, don't hand-roll guards.

use clap::{Parser, Subcommand};

/// {{project-name}} — this repo's embedded dev/release automation (xtask).
#[derive(Parser)]
#[command(version, about = "this repo's embedded dev/release automation (xtask)")]
pub struct Cli {
    #[command(subcommand)]
    pub command: Command,
}

/// The verb surface. Each arm is one automation task its justfile recipe forwards into
/// (`cargo run -p {{project-name}} -- <verb>`). Express mutually-exclusive flags with clap's
/// `conflicts_with` (see `Test`'s `--e2e`/`--all`), never a runtime `if a && b`. The
/// `test`/`up`/`ship` arms are stubs — keep their flag surface, replace the noop bodies.
#[derive(Subcommand)]
pub enum Command {
    /// Format all Rust (rustfmt, pinned nightly) and Markdown (mdformat) in place.
    Fmt,
    /// Verify Rust + Markdown formatting without writing; exits non-zero on drift.
    FmtCheck,
    /// Apply Clippy's machine-applicable lint fixes to the Rust crates.
    Fix {
        /// Extra args forwarded verbatim to `cargo clippy --fix` (e.g. `-- -W clippy::pedantic`).
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        args: Vec<String>,
    },
    /// One-time dev-host setup that runs *after* the toolchain exists (deps, installs, links).
    /// The toolchain install itself stays in `bootstrap.sh` — see that file.
    Bootstrap,
    /// Run the test suite. Terse by default; `--verbose` streams full tool logs. `--e2e` and
    /// `--all` select scope and are mutually exclusive. (Stub — wire up the real runner.)
    Test {
        /// Stream full tool logs live instead of the terse default.
        #[arg(long)]
        verbose: bool,
        /// E2E-only scope (mutually exclusive with `--all`).
        #[arg(long, conflicts_with = "all")]
        e2e: bool,
        /// Full suite — unit + e2e (mutually exclusive with `--e2e`).
        #[arg(long)]
        all: bool,
    },
    /// Run the app/service locally. `-r`/`--release` runs the optimized build. (Stub.)
    Up {
        /// Run the optimized release build instead of debug/dev.
        #[arg(short = 'r', long)]
        release: bool,
    },
    /// Build the release artifact. Runs the `test --all` preflight unless `-f`/`--force`. (Stub.)
    Ship {
        /// Skip only the test preflight; still build + verify the artifact.
        #[arg(short = 'f', long)]
        force: bool,
    },
}
