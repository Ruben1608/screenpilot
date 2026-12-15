use serde::Serialize;
use specta::Type;

/// What every command returns when it fails. The UI shows `message` as is.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ApiError {
    pub code: ApiErrorCode,
    pub message: String,
}

/// Stable, machine-readable error categories.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum ApiErrorCode {
    /// The input was rejected; the message says how to fix it.
    Validation,
    /// The local database failed.
    Storage,
    /// Something unexpected happened: a bug.
    Internal,
}

impl ApiError {
    /// The message tells the user what to change.
    pub fn validation(message: impl Into<String>) -> Self {
        Self {
            code: ApiErrorCode::Validation,
            message: message.into(),
        }
    }

    pub fn internal(message: impl Into<String>) -> Self {
        Self {
            code: ApiErrorCode::Internal,
            message: message.into(),
        }
    }
}

impl From<sp_core::ValidationError> for ApiError {
    fn from(err: sp_core::ValidationError) -> Self {
        Self {
            code: ApiErrorCode::Validation,
            message: err.to_string(),
        }
    }
}

impl From<sp_store::StoreError> for ApiError {
    fn from(err: sp_store::StoreError) -> Self {
        Self {
            code: ApiErrorCode::Storage,
            message: format!("The local database failed: {err}"),
        }
    }
}
