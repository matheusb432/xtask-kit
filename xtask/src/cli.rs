//! CLI definition.

use clap::{Parser, Subcommand};

use crate::{
    verb::Verb,
    verbs::{ship::ShipArguments, test::TestArguments, up::UpArguments},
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
    /// Run tests.
    #[command(name = Verb::TEST.as_str())]
    Test(TestArguments),
    /// Run the app.
    #[command(name = Verb::UP.as_str())]
    Up(UpArguments),
    /// Run the release stub.
    #[command(name = Verb::SHIP.as_str())]
    Ship(ShipArguments),
}
