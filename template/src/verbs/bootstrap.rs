//! `bootstrap` — one-time dev-host setup that runs *after* the toolchain exists.
//! The toolchain install itself stays in `bootstrap.sh` (chicken-and-egg — see that file).

use anyhow::Result;

use crate::proc::{self, Status};

/// Brings the dev host up: deps, installs, links.
pub(crate) fn run() -> Result<()> {
    // TODO: replace with the real bring-up steps (e.g. `npm install`, fixtures, links).
    proc::run("noop", "true", &[])?;
    proc::result("bootstrap", Status::Pass);
    Ok(())
}
