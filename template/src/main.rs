//! Repository automation.

use anyhow::Result;
use clap::Parser;

mod cli;
mod process;
mod project;
mod task;
mod verb;
mod verbs;

fn main() {
    if let Err(error) = run() {
        eprintln!("Error: {error:#}");
        std::process::exit(1);
    }
}

fn run() -> Result<()> {
    use cli::Command;

    match cli::Cli::parse().command {
        Command::Test(arguments) => verbs::test::run(&arguments),
        Command::Up(arguments) => verbs::up::run(arguments.profile()),
        Command::Ship(arguments) => verbs::ship::run(arguments.force),
    }
}
