use std::path::PathBuf;

/// Reports runner configuration and execution failures.
#[derive(Debug, thiserror::Error)]
#[error(transparent)]
pub struct Error(#[from] ErrorKind);

#[derive(Debug, thiserror::Error)]
enum ErrorKind {
    #[error("{0}")]
    Configuration(String),
    #[error("{action} `{path}`: {source}")]
    Io {
        action: &'static str,
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("{failed} test process(es) failed")]
    TestsFailed { failed: usize },
    #[error("{0}")]
    Runner(String),
}

impl Error {
    pub(super) fn configuration(message: impl Into<String>) -> Self {
        Self(ErrorKind::Configuration(message.into()))
    }

    pub(super) fn io(
        action: &'static str,
        path: impl Into<PathBuf>,
        source: std::io::Error,
    ) -> Self {
        Self(ErrorKind::Io {
            action,
            path: path.into(),
            source,
        })
    }

    pub(super) fn runner(message: impl Into<String>) -> Self {
        Self(ErrorKind::Runner(message.into()))
    }

    pub(super) fn tests_failed(failed: usize) -> Self {
        Self(ErrorKind::TestsFailed { failed })
    }
}
