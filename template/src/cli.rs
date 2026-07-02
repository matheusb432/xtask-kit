//! Command-line surface. clap derives `--help` from the doc comments here and on each verb's
//! `Args` struct — keep them the single source of truth for the verb documentation.

use clap::{Parser, Subcommand};

use crate::verbs::{fmt::FixArgs, ship::ShipArgs, test::TestArgs, up::UpArgs};

/// {{project-name}} — this repo's embedded dev/release automation (xtask).
#[derive(Parser)]
#[command(version, about = "this repo's embedded dev/release automation (xtask)")]
pub(crate) struct Cli {
    #[command(subcommand)]
    pub(crate) command: Command,
}

/// One arm per automation verb, each dispatched to its [`crate::verbs`] module.
/// Express mutually-exclusive flags with clap's `conflicts_with`, never a runtime guard.
#[derive(Subcommand)]
pub(crate) enum Command {
    /// Format the repo in place (stable rustfmt; nightly rustfmt and mdformat are marker-gated).
    Fmt,
    /// Verify formatting and lint without writing; exits non-zero on drift.
    FmtCheck,
    /// Apply Clippy's machine-applicable lint fixes, then reformat.
    Fix(FixArgs),
    /// One-time dev-host setup after the toolchain exists (`bootstrap.sh` installs the toolchain).
    Bootstrap,
    /// Run the test suite. (Stub — wire up the real runner.)
    Test(TestArgs),
    /// Run the app/service locally. (Stub.)
    Up(UpArgs),
    /// Build the release artifact, preflighting `test --all` unless forced. (Stub.)
    Ship(ShipArgs),
}
