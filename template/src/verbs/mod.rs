//! One module per automation verb.
//!
//! To add a verb: create a module here with a `run` function (plus a clap `Args` struct when it
//! takes flags), then add a [`crate::cli::Command`] arm and its dispatch line in `main.rs`.

pub(crate) mod bootstrap;
pub(crate) mod fmt;
pub(crate) mod ship;
pub(crate) mod test;
pub(crate) mod up;
