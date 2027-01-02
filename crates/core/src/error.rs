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
    ForbiddenHost,
    NotFound,
    Network,
    HashMismatch,
    DiskFull,
    JavaUnavailable,
    RateLimited,
    SignInFailed,
    SignInDeclined,
    SignInTimeout,
    SignInExpired,
    XboxBanned,
    XboxNoProfile,
    XboxRegion,
    XboxAgeVerification,
    XboxChildAccount,
    XboxDenied,
    AppNotApproved,
    GameNotOwned,
    NoGameProfile,
    SecretStorage,
    Busy,
    Conflict,
    FileInUse,
    Changed,
    NotText,
    NoWorld,
    AlreadyRunning,
    NoDataFolder,
    NoAccount,
    KeyRefused,
    NoKey,
    HookFailed,
    Cancelled,
    Internal,
}

/// Why an account cannot be used. Every case needs a different action from the user.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum AuthError {
    #[error("Microsoft rejected the sign-in: {0}")]
    Failed(String),
    #[error("the sign-in was declined")]
    Declined,
    #[error("the sign-in was not completed in time")]
    Timeout,
    /// The stored session no longer works.
    #[error("the session expired, sign in again")]
    Expired,
    #[error("the account is banned from Xbox")]
    XboxBanned,
    #[error("the account has no Xbox profile")]
    XboxNoProfile,
    #[error("Xbox is not available in the region of the account")]
    XboxRegion,
    #[error("the account needs age verification")]
    XboxAgeVerification,
    #[error("child account outside a family group")]
    XboxChildAccount,
    /// XSTS code without a known meaning.
    #[error("Xbox denied access (code {0})")]
    XboxDenied(u64),
    #[error("Mojang has not approved this application ID")]
    AppNotApproved,
    #[error("the account does not own Minecraft: Java Edition")]
    GameNotOwned,
    #[error("the account owns the game but has no profile yet")]
    NoGameProfile,
    #[error("the credential store of the system is not available: {0}")]
    SecretStorage(String),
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
    /// A modpack wants files from a place that is not trusted.
    #[error("files cannot come from {0}")]
    ForbiddenHost(String),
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
    #[error("too many requests to {0}")]
    RateLimited(String),
    #[error(transparent)]
    Auth(#[from] AuthError),
    /// The instance is being installed or played.
    #[error("{0} is in use")]
    Busy(String),
    /// A file or a mod is already there.
    #[error("it is already there: {0}")]
    Conflict(String),
    /// Another program does not let it change, such as a server that is running.
    #[error("another program is using {0}")]
    FileInUse(String),
    /// Someone else changed a file that is being edited.
    #[error("it changed meanwhile: {0}")]
    Changed(String),
    #[error("not a text that can be edited: {0}")]
    NotText(String),
    /// Data packs belong to a world.
    #[error("no world was chosen")]
    NoWorld,
    #[error("another launcher is using the same data folder")]
    AlreadyRunning,
    /// The user moved the data to a folder that is not there now.
    #[error("the data folder is not there: {0}")]
    NoDataFolder(String),
    #[error("no account; sign in first")]
    NoAccount,
    /// A source does not accept the key of the user.
    #[error("{0} refused the key")]
    KeyRefused(String),
    /// A source needs a key that is not there.
    #[error("{0} needs a key")]
    NoKey(String),
    /// A command of the user, before or after the game.
    #[error("a hook failed: {0}")]
    Hook(String),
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
            Self::ForbiddenHost(_) => ErrorCode::ForbiddenHost,
            Self::NotFound(_) => ErrorCode::NotFound,
            Self::Network { .. } => ErrorCode::Network,
            Self::HashMismatch { .. } => ErrorCode::HashMismatch,
            Self::DiskFull { .. } => ErrorCode::DiskFull,
            Self::JavaUnavailable(_) => ErrorCode::JavaUnavailable,
            Self::RateLimited(_) => ErrorCode::RateLimited,
            Self::Auth(error) => match error {
                AuthError::Failed(_) => ErrorCode::SignInFailed,
                AuthError::Declined => ErrorCode::SignInDeclined,
                AuthError::Timeout => ErrorCode::SignInTimeout,
                AuthError::Expired => ErrorCode::SignInExpired,
                AuthError::XboxBanned => ErrorCode::XboxBanned,
                AuthError::XboxNoProfile => ErrorCode::XboxNoProfile,
                AuthError::XboxRegion => ErrorCode::XboxRegion,
                AuthError::XboxAgeVerification => ErrorCode::XboxAgeVerification,
                AuthError::XboxChildAccount => ErrorCode::XboxChildAccount,
                AuthError::XboxDenied(_) => ErrorCode::XboxDenied,
                AuthError::AppNotApproved => ErrorCode::AppNotApproved,
                AuthError::GameNotOwned => ErrorCode::GameNotOwned,
                AuthError::NoGameProfile => ErrorCode::NoGameProfile,
                AuthError::SecretStorage(_) => ErrorCode::SecretStorage,
            },
            Self::Busy(_) => ErrorCode::Busy,
            Self::Conflict(_) => ErrorCode::Conflict,
            Self::FileInUse(_) => ErrorCode::FileInUse,
            Self::Changed(_) => ErrorCode::Changed,
            Self::NotText(_) => ErrorCode::NotText,
            Self::NoWorld => ErrorCode::NoWorld,
            Self::AlreadyRunning => ErrorCode::AlreadyRunning,
            Self::NoDataFolder(_) => ErrorCode::NoDataFolder,
            Self::NoAccount => ErrorCode::NoAccount,
            Self::KeyRefused(_) => ErrorCode::KeyRefused,
            Self::NoKey(_) => ErrorCode::NoKey,
            Self::Hook(_) => ErrorCode::HookFailed,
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
            Self::HashMismatch { .. } | Self::RateLimited(_) => true,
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
            details: match error {
                AppError::NoDataFolder(path) => Some(path),
                _ => None,
            },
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
