//! `up` — run the app/service locally.

use anyhow::Result;
use clap::Args;

use crate::proc::{self, Status};

/// Flags for the `up` verb.
#[derive(Args)]
pub(crate) struct UpArgs {
    /// Run the optimized release build instead of debug/dev.
    #[arg(short = 'r', long)]
    release: bool,
}

impl UpArgs {
    pub(crate) fn profile(&self) -> Profile {
        if self.release {
            Profile::Release
        } else {
            Profile::Debug
        }
    }
}

/// Build profile the app launches under.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Profile {
    Debug,
    Release,
}

impl std::fmt::Display for Profile {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Debug => "debug",
            Self::Release => "release",
        })
    }
}

/// Launches the app under `profile`. Stub — replace the noop with the real launch,
/// e.g. `proc::run("up", "cargo", &["run", "--release"])`.
pub(crate) fn run(profile: Profile) -> Result<()> {
    eprintln!("starting app ({profile})…");
    // TODO: replace with the real launch command.
    proc::run("up", "true", &[])?;
    proc::result("up", Status::Pass);
    Ok(())
}
