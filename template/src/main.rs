//! `{{project-name}}` — this repo's embedded dev/release automation harness.
//!
//! Invoked as `cargo run -p {{project-name}} -- <verb>` from the justfile; never installed (it is a
//! workspace member built on demand). Recipe bodies stay one-line forwarders into these verbs;
//! all automation *logic* lives here in Rust, not in shell. Add verbs to [`cli::Command`] — the
//! `test`/`up`/`ship` stubs are the canonical examples to fill in.

use anyhow::Result;
use clap::Parser;

mod cli;
mod fmt;
mod proc;
#[path = "lib/mod.rs"]
mod shared;

fn main() {
    if let Err(e) = run(cli::Cli::parse()) {
        eprintln!("Error: {e:#}");
        std::process::exit(1);
    }
}

/// Dispatch one parsed verb to its handler.
fn run(cli: cli::Cli) -> Result<()> {
    match cli.command {
        cli::Command::Fmt => fmt::fmt(),
        cli::Command::FmtCheck => fmt::fmt_check(),
        cli::Command::Fix { args } => fmt::fix(&args),
        cli::Command::Bootstrap => bootstrap(),
        cli::Command::Test { verbose, e2e, all } => test(verbose, e2e, all),
        cli::Command::Up { release } => up(release),
        cli::Command::Ship { force } => ship(force),
    }
}

/// One-time dev-host setup that runs *after* the toolchain exists (deps, installs, links).
/// The toolchain install itself stays in `bootstrap.sh` (chicken-and-egg — see that file).
fn bootstrap() -> Result<()> {
    // TODO: replace with the real bring-up steps (e.g. `npm install`, fixtures, links).
    proc::run("noop", "true", &[])?;
    proc::result("bootstrap", "PASS");
    Ok(())
}

/// Run the test suite. Terse by default; `--verbose` opts into full output. `--e2e`/`--all`
/// select scope (clap enforces their exclusivity). Stub — replace the noop with the real runner,
/// e.g. `proc::run("test", "cargo", &["test", "--quiet"])`, dropping `--quiet`/adding
/// `-- --nocapture` under `--verbose`.
fn test(verbose: bool, e2e: bool, all: bool) -> Result<()> {
    let scope = if e2e {
        "e2e"
    } else if all {
        "all"
    } else {
        "unit"
    };
    if verbose {
        eprintln!("running {scope} tests (verbose)…");
    }
    // TODO: replace with the real runner for the selected scope.
    proc::run("test", "true", &[])?;
    proc::result("test", "PASS");
    Ok(())
}

/// Run the app/service locally in debug/dev, or the optimized build under `--release`. Stub —
/// replace the noop with the real launch, e.g. `proc::run("up", "cargo", &["run", "--release"])`.
fn up(release: bool) -> Result<()> {
    let profile = if release { "release" } else { "debug" };
    eprintln!("starting app ({profile})…");
    // TODO: replace with the real launch command.
    proc::run("up", "true", &[])?;
    proc::result("up", "PASS");
    Ok(())
}

/// Build the release artifact. Runs the `test --all` preflight first unless `--force` (which skips
/// only the preflight, never the build/verify). Stub — replace the noop with the real staged build
/// (cross-build → verify artifact); keep the preflight wiring.
fn ship(force: bool) -> Result<()> {
    if force {
        eprintln!("ship: --force — skipping the test preflight");
    } else {
        test(false, false, true)?; // preflight = the full suite
    }
    // TODO: replace with the real release build + artifact verification.
    proc::run("ship", "true", &[])?;
    proc::result("ship", "PASS");
    Ok(())
}
