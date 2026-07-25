#[allow(
    dead_code,
    reason = "The private execution module has only test callers."
)]
mod artifact_paths;
#[allow(
    dead_code,
    reason = "The private execution module has only test callers."
)]
mod capture;
mod definition;
#[allow(
    dead_code,
    reason = "The private execution module has only test callers."
)]
mod engine;
mod error;
mod manifest;
#[allow(
    dead_code,
    reason = "The private execution module has only test callers."
)]
mod report;

pub use definition::{Run, Test};
pub use error::Error;

pub mod summary;

/// Names the evidence output environment variable.
pub const TEST_EVIDENCES_OUTPUT_PATH_ENV: &str = "TEST_EVIDENCES_OUTPUT_PATH";

/// Parses captured test output into a summary.
pub type SummaryParser = fn(&str) -> Option<String>;
