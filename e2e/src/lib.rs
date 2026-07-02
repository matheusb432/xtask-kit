//! Test-support library for xtask-kit's e2e suite: template generation, host-repo scaffolding,
//! a PATH-allowlist sandbox, and captured process runs. The journeys live in `tests/`.

pub mod generate;
pub mod host_repo;
pub mod run;
#[cfg(unix)]
pub mod sandbox;
