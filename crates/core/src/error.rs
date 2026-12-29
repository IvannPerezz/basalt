//! Domain errors and their serializable form for the UI.

use serde::Serialize;

/// Stable identifier the frontend uses to pick a translated message.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "snake_case")]
pub enum ErrorCode {
    Io,
    InvalidInput,
    InvalidData,
    UnsafePath,
    NotFound,
    Network,
    HashMismatch,
    DiskFull,
    JavaUnavailable,
    Cancelled,
    Internal,
}

#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("invalid input: {0}")]
    InvalidInput(String),
    /// Something downloaded or read from disk does not have the expected format.
    #[error("invalid data: {0}")]
    InvalidData(String),
    #[error("unsafe path: {0}")]
    UnsafePath(String),
    #[error("not found: {0}")]
    NotFound(String),
    #[error("network error: {message}")]
    Network { message: String, retryable: bool },
    #[error("hash mismatch in {file}: expected {expected}, got {actual}")]
    HashMismatch {
        file: String,
        expected: String,
        actual: String,
    },
    #[error("not enough disk space: {needed} bytes needed, {available} available")]
    DiskFull { needed: u64, available: u64 },
    #[error("no usable Java: {0}")]
    JavaUnavailable(String),
    #[error("operation cancelled")]
    Cancelled,
    #[error("internal error: {0}")]
    Internal(String),
}

impl AppError {
    #[must_use]
    pub fn code(&self) -> ErrorCode {
        match self {
            Self::Io(_) => ErrorCode::Io,
            Self::InvalidInput(_) => ErrorCode::InvalidInput,
            Self::InvalidData(_) => ErrorCode::InvalidData,
            Self::UnsafePath(_) => ErrorCode::UnsafePath,
            Self::NotFound(_) => ErrorCode::NotFound,
            Self::Network { .. } => ErrorCode::Network,
            Self::HashMismatch { .. } => ErrorCode::HashMismatch,
            Self::DiskFull { .. } => ErrorCode::DiskFull,
            Self::JavaUnavailable(_) => ErrorCode::JavaUnavailable,
            Self::Cancelled => ErrorCode::Cancelled,
            Self::Internal(_) => ErrorCode::Internal,
        }
    }

    /// Whether repeating the same operation could succeed without changing the input.
    #[must_use]
    pub fn retryable(&self) -> bool {
        use std::io::ErrorKind::{ConnectionReset, Interrupted, TimedOut, WouldBlock};
        match self {
            Self::Io(e) => matches!(
                e.kind(),
                ConnectionReset | Interrupted | TimedOut | WouldBlock
            ),
            Self::Network { retryable, .. } => *retryable,
            // A damaged transfer: downloading it again usually works.
            Self::HashMismatch { .. } => true,
            _ => false,
        }
    }
}

/// Error shape that crosses the IPC boundary.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct IpcError {
    pub code: ErrorCode,
    /// English text for logs. The UI translates `code` instead of showing this.
    pub message: String,
    pub details: Option<String>,
    pub retryable: bool,
}

impl From<AppError> for IpcError {
    fn from(error: AppError) -> Self {
        Self {
            code: error.code(),
            retryable: error.retryable(),
            message: error.to_string(),
            details: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io;

    #[test]
    fn serializes_the_documented_shape() {
        let ipc = IpcError::from(AppError::InvalidInput("empty name".into()));
        assert_eq!(
            serde_json::to_value(ipc).unwrap(),
            serde_json::json!({
                "code": "invalid_input",
                "message": "invalid input: empty name",
                "details": null,
                "retryable": false,
            })
        );
    }

    #[test]
    fn only_transient_io_errors_are_retryable() {
        assert!(AppError::from(io::Error::from(io::ErrorKind::TimedOut)).retryable());
        assert!(!AppError::from(io::Error::from(io::ErrorKind::NotFound)).retryable());
        assert!(!AppError::Cancelled.retryable());
    }
}
