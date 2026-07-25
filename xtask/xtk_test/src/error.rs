use std::path::PathBuf;

/// Reports runner configuration and execution failures.
#[derive(Debug, thiserror::Error)]
#[error(transparent)]
pub struct Error(#[from] ErrorKind);

#[derive(Debug, thiserror::Error)]
pub(super) enum ErrorKind {
    #[error("{0}")]
    Configuration(String),
    #[allow(dead_code, reason = "Reserved for test-process failures.")]
    #[error("{action} `{path}`: {source}")]
    Io {
        action: &'static str,
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[allow(dead_code, reason = "Reserved for aggregate test failures.")]
    #[error("{failed} test process(es) failed")]
    TestsFailed { failed: usize },
}

impl Error {
    pub(super) fn configuration(message: impl Into<String>) -> Self {
        Self(ErrorKind::Configuration(message.into()))
    }
}
