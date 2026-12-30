use thiserror::Error;

/// Domain errors. `Validation` messages are written for the operator and shown as-is in the UI.
#[derive(Debug, Error)]
pub enum AppError {
    #[error("file system error: {0}")]
    Io(#[from] std::io::Error),

    #[error("database error: {0}")]
    Database(#[from] rusqlite::Error),

    #[error("CSV error: {0}")]
    Csv(#[from] csv::Error),

    #[error("settings file is invalid: {0}")]
    ConfigParse(String),

    #[error("settings could not be saved: {0}")]
    ConfigWrite(String),

    #[error("{0}")]
    Validation(String),

    #[error("camera error: {0}")]
    Camera(String),
}
