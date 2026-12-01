use std::time::Duration;

/// Extension implementation error. The message is meant for the user (shown in the UI), so it
/// must not contain secret values (keys, headers). The kind of error is carried by the variant.
#[derive(Debug, thiserror::Error)]
pub enum ExtError {
    #[error("not found")]
    NotFound,
    #[error("{0}")]
    Invalid(String),
    #[error("{0}")]
    NotConfigured(String),
    #[error("{0}")]
    Unauthorized(String),
    #[error("{0}")]
    Unavailable(String),
    #[error("{0}")]
    Unsupported(String),
    #[error("timed out ({0:?})")]
    Timeout(Duration),
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[error("{0}")]
    Other(String),
}

pub type ExtResult<T> = Result<T, ExtError>;
