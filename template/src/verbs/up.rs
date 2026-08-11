//! Local app runner.

use anyhow::Result;
use clap::Args;

use crate::{
    process::{self, Status},
    project,
    verb::Verb,
};

#[derive(Args)]
pub(crate) struct UpArguments {
    /// Use the release profile.
    #[arg(short = 'r', long)]
    release: bool,
}

impl UpArguments {
    pub(crate) fn profile(&self) -> Profile {
        if self.release {
            Profile::Release
        } else {
            Profile::Debug
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) enum Profile {
    Debug,
    Release,
}

impl std::fmt::Display for Profile {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Self::Debug => "debug",
            Self::Release => "release",
        })
    }
}

pub(crate) fn run(profile: Profile) -> Result<()> {
    eprintln!("starting app ({profile})...");
    process::run_step(&project::up_step(profile))?;
    process::result(Verb::UP, Status::Pass);
    Ok(())
}
