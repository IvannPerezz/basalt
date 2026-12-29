//! Domain errors and their serializable form for the UI.

use serde::Serialize;

/// Stable identifier the frontend uses to pick a translated message.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "snake_case")]
pub enum ErrorCode {
    Io,
    InvalidInput,
    Cancelled,
    Internal,
}

#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("invalid input: {0}")]
    InvalidInput(String),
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
            Self::InvalidInput(_) | Self::Cancelled | Self::Internal(_) => false,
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
