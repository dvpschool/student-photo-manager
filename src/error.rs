use thiserror::Error;

/// Domain errors that the UI can show to the operator.
/// Unexpected failures are propagated as `anyhow::Error` in `main`.
#[derive(Debug, Error)]
pub enum AppError {
    #[error("file system error: {0}")]
    Io(#[from] std::io::Error),

    #[error("settings file is invalid: {0}")]
    ConfigParse(String),

    #[error("settings could not be saved: {0}")]
    ConfigWrite(String),
}
