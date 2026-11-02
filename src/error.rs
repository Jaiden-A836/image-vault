//! Application error types.

use thiserror::Error;

#[derive(Debug, Error)]
pub enum VaultError {
    #[error("database error: {0}")]
    Database(#[from] rusqlite::Error),
    #[error("image error: {0}")]
    Image(#[from] image::ImageError),
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("EXIF error: {0}")]
    Exif(String),
    #[error("{0}")]
    Message(String),
}

pub type VaultResult<T> = Result<T, VaultError>;
