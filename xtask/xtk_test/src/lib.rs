mod definition;
mod error;
mod manifest;

pub use definition::{Run, Test};
pub use error::Error;

pub mod summary;

/// Names the evidence output environment variable.
pub const TEST_EVIDENCES_OUTPUT_PATH_ENV: &str = "TEST_EVIDENCES_OUTPUT_PATH";

/// Parses captured test output into a summary.
pub type SummaryParser = fn(&str) -> Option<String>;
