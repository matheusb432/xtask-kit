//! Repository automation.

use anyhow::Result;
use clap::Parser;

mod cli;
mod process;
mod project;
pub mod task;
mod verb;
mod verbs;

pub fn run() -> Result<()> {
    use cli::Command;

    match cli::Cli::parse().command {
        Command::Format => verbs::format::run(),
        Command::FormatCheck => verbs::format::check(),
        Command::Lint => verbs::lint::run(),
        Command::Check => verbs::check::run(),
        Command::Fix(arguments) => verbs::fix::run(&arguments.arguments_extra),
        Command::Bootstrap => verbs::bootstrap::run(),
        Command::Test(arguments) => verbs::test::run(&arguments),
        Command::Up(arguments) => verbs::up::run(arguments.profile()),
        Command::Ship(arguments) => verbs::ship::run(arguments.force),
    }
}
