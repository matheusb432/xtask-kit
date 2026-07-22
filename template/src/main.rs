//! Repository automation.

use anyhow::Result;
use clap::Parser;

mod cli;
mod gate;
mod process;
mod project;
mod task;
mod verb;
mod verbs;

fn main() {
    if let Err(error) = run(cli::Cli::parse().command) {
        eprintln!("Error: {error:#}");
        std::process::exit(1);
    }
}

fn run(command: cli::Command) -> Result<()> {
    use cli::Command;
    match command {
        Command::Format => verbs::format::run(),
        Command::FormatCheck => verbs::format::check(),
        Command::Lint => verbs::lint::run(),
        Command::Check => verbs::check::run(),
        Command::Fix(arguments) => verbs::fix::run(&arguments.arguments_extra),
        Command::Bootstrap => verbs::bootstrap::run(),
        Command::Test(arguments) => verbs::test::run(arguments.scope, arguments.verbose),
        Command::Up(arguments) => verbs::up::run(arguments.profile()),
        Command::Ship(arguments) => verbs::ship::run(arguments.force),
    }
}
