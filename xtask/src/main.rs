use anyhow::Result;
use clap::Parser;

mod cli;
mod process;
mod task;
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
        Command::Up(arguments) => verbs::up::run(&arguments),
        Command::Ship(arguments) => verbs::ship::run(&arguments),
    }
}
