//! CLI definition.

use clap::{Parser, Subcommand};

use crate::{
    verb::Verb,
    verbs::{
        fix::Arguments as FixArguments, ship::ShipArguments, test::TestArguments, up::UpArguments,
    },
};

#[derive(Parser)]
#[command(
    version,
    about = "Repository automation",
    styles = clap_cargo::style::CLAP_STYLING
)]
pub(crate) struct Cli {
    #[command(subcommand)]
    pub(crate) command: Command,
}

#[derive(Subcommand)]
pub(crate) enum Command {
    /// Format the repository.
    #[command(name = Verb::FORMAT.as_str())]
    Format,
    /// Check formatting without modifying files.
    #[command(name = Verb::FORMAT_CHECK.as_str())]
    FormatCheck,
    /// Run repository linters.
    #[command(name = Verb::LINT.as_str())]
    Lint,
    /// Run the complete read-only static quality gate.
    #[command(name = Verb::CHECK.as_str())]
    Check,
    /// Apply Clippy fixes, then format.
    #[command(name = Verb::FIX.as_str())]
    Fix(FixArguments),
    /// Set up the development environment after Rust is installed.
    #[command(name = Verb::BOOTSTRAP.as_str())]
    Bootstrap,
    /// Run tests.
    #[command(name = Verb::TEST.as_str())]
    Test(TestArguments),
    /// Run the app locally. (Stub.)
    #[command(name = Verb::UP.as_str())]
    Up(UpArguments),
    /// Run the release workflow. (Stub.)
    #[command(name = Verb::SHIP.as_str())]
    Ship(ShipArguments),
}
