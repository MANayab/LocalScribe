//! Error contract for the IPC layer
//!
//! Defines the error taxonomy, correlation IDs, and standardized error responses
//! for all IPC commands and events.

use crate::CONTRACT_VERSION;
use localscribe_core::LocalScribeError;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::fmt;
use uuid::Uuid;

/// Error severity levels
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ErrorSeverity {
    Info,
    Warning,
    Error,
    Critical,
}

/// Error categories for taxonomy
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ErrorCategory {
    /// Validation errors (4xx equivalent)
    Validation,
    /// Not found errors
    NotFound,
    /// Permission/authorization errors
    Permission,
    /// Resource exhausted (rate limits, disk space, memory)
    ResourceExhausted,
    /// Internal system errors (5xx equivalent)
    Internal,
    /// External service errors (model, audio device, etc.)
    External,
    /// Contract version mismatch
    VersionMismatch,
    /// Operation cancelled by user
    Cancelled,
    /// Feature not implemented
    NotImplemented,
}

/// Standardized error code
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ErrorCode {
    // Validation errors (1000-1999)
    InvalidInput = 1000,
    InvalidUuid = 1001,
    InvalidPagination = 1002,
    InvalidSource = 1003,
    InvalidModelTier = 1004,
    InvalidExportFormat = 1005,
    ValidationFailed = 1006,
    TextTooLong = 1007,
    TooManyItems = 1008,

    // Not found errors (2000-2999)
    MeetingNotFound = 2000,
    SegmentNotFound = 2001,
    SpeakerNotFound = 2002,
    ModelNotFound = 2003,
    ExtractionNotFound = 2004,
    OperationNotFound = 2005,
    DeviceNotFound = 2006,

    // Permission errors (3000-3999)
    PermissionDenied = 3000,
    DeviceAccessDenied = 3001,
    FileAccessDenied = 3002,

    // Resource exhausted (4000-4999)
    DiskSpaceExhausted = 4000,
    MemoryExhausted = 4001,
    RateLimited = 4002,
    TooManyConcurrentOperations = 4003,

    // Internal errors (5000-5999)
    InternalError = 5000,
    DatabaseError = 5001,
    SerializationError = 5002,
    AudioEngineError = 5003,
    LlmEngineError = 5004,
    ModelLoadError = 5005,
    TranscriptionError = 5006,
    VADError = 5007,

    // External errors (6000-6999)
    ModelInferenceError = 6000,
    AudioDeviceError = 6001,
    FileSystemError = 6002,

    // Version mismatch (7000-7999)
    ContractVersionMismatch = 7000,
    ApiVersionUnsupported = 7001,

    // Cancelled (8000-8999)
    OperationCancelled = 8000,

    // Not implemented (9000-9999)
    NotImplemented = 9000,
}

impl ErrorCode {
    /// Get the category for this error code
    pub fn category(&self) -> ErrorCategory {
        match *self as u16 {
            1000..=1999 => ErrorCategory::Validation,
            2000..=2999 => ErrorCategory::NotFound,
            3000..=3999 => ErrorCategory::Permission,
            4000..=4999 => ErrorCategory::ResourceExhausted,
            5000..=5999 => ErrorCategory::Internal,
            6000..=6999 => ErrorCategory::External,
            7000..=7999 => ErrorCategory::VersionMismatch,
            8000..=8999 => ErrorCategory::Cancelled,
            9000..=9999 => ErrorCategory::NotImplemented,
            _ => ErrorCategory::Internal,
        }
    }

    /// Get default severity for this error code
    pub fn default_severity(&self) -> ErrorSeverity {
        match self.category() {
            ErrorCategory::Validation => ErrorSeverity::Warning,
            ErrorCategory::NotFound => ErrorSeverity::Warning,
            ErrorCategory::Permission => ErrorSeverity::Error,
            ErrorCategory::ResourceExhausted => ErrorSeverity::Error,
            ErrorCategory::Internal => ErrorSeverity::Critical,
            ErrorCategory::External => ErrorSeverity::Error,
            ErrorCategory::VersionMismatch => ErrorSeverity::Error,
            ErrorCategory::Cancelled => ErrorSeverity::Info,
            ErrorCategory::NotImplemented => ErrorSeverity::Warning,
        }
    }
}

/// Correlation ID for request tracing
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct CorrelationId(pub String);

impl CorrelationId {
    pub fn new() -> Self {
        Self(Uuid::new_v4().to_string())
    }

    pub fn from_string(s: String) -> Self {
        Self(s)
    }
}

impl Default for CorrelationId {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Display for CorrelationId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// Standardized error response envelope
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ErrorResponse {
    pub code: ErrorCode,
    pub message: String,
    pub severity: ErrorSeverity,
    pub category: ErrorCategory,
    pub correlation_id: CorrelationId,
    pub contract_version: String,
    pub details: Option<serde_json::Value>,
    pub recoverable: bool,
    pub retry_after_ms: Option<u64>,
}

impl ErrorResponse {
    /// Create a new error response
    pub fn new(code: ErrorCode, message: impl Into<String>) -> Self {
        let correlation_id = CorrelationId::new();
        Self {
            code,
            message: message.into(),
            severity: code.default_severity(),
            category: code.category(),
            correlation_id,
            contract_version: CONTRACT_VERSION.to_string(),
            details: None,
            recoverable: Self::is_recoverable_category(code.category()),
            retry_after_ms: None,
        }
    }

    /// Create with custom correlation ID
    pub fn with_correlation_id(
        code: ErrorCode,
        message: impl Into<String>,
        correlation_id: CorrelationId,
    ) -> Self {
        let mut err = Self::new(code, message);
        err.correlation_id = correlation_id;
        err
    }

    /// Add structured details
    pub fn with_details(mut self, details: serde_json::Value) -> Self {
        self.details = Some(details);
        self
    }

    /// Set recoverable flag
    pub fn with_recoverable(mut self, recoverable: bool) -> Self {
        self.recoverable = recoverable;
        self
    }

    /// Set retry after milliseconds
    pub fn with_retry_after(mut self, ms: u64) -> Self {
        self.retry_after_ms = Some(ms);
        self
    }

    /// Set severity
    pub fn with_severity(mut self, severity: ErrorSeverity) -> Self {
        self.severity = severity;
        self
    }

    /// Check if error category is typically recoverable
    fn is_recoverable_category(category: ErrorCategory) -> bool {
        matches!(
            category,
            ErrorCategory::ResourceExhausted | ErrorCategory::External | ErrorCategory::Cancelled
        )
    }
}

impl fmt::Display for ErrorResponse {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "[{}] {}: {} (correlation: {})",
            self.code as u16, self.category as u8, self.message, self.correlation_id
        )
    }
}

impl std::error::Error for ErrorResponse {}

/// Result type alias for IPC commands
pub type IpcResult<T> = Result<T, ErrorResponse>;

/// Convert from localscribe-core errors
impl From<LocalScribeError> for ErrorResponse {
    fn from(err: LocalScribeError) -> Self {
        let (code, message) = match err {
            LocalScribeError::Audio(e) => (ErrorCode::AudioEngineError, e.to_string()),
            LocalScribeError::Model(e) => (ErrorCode::ModelLoadError, e.to_string()),
            LocalScribeError::Serialization(e) => (ErrorCode::SerializationError, e.to_string()),
            LocalScribeError::Config(e) => (ErrorCode::InternalError, e.to_string()),
            LocalScribeError::Transcription(e) => (ErrorCode::TranscriptionError, e.to_string()),
            LocalScribeError::Extraction(e) => (ErrorCode::LlmEngineError, e.to_string()),
            LocalScribeError::ModelNotFound(e) => (ErrorCode::ModelNotFound, e.to_string()),
            LocalScribeError::InvalidInput(e) => (ErrorCode::ValidationFailed, e.to_string()),
            LocalScribeError::Internal(e) => (ErrorCode::InternalError, e.to_string()),
        };
        ErrorResponse::new(code, message)
    }
}

/// Convert from anyhow errors
impl From<anyhow::Error> for ErrorResponse {
    fn from(err: anyhow::Error) -> Self {
        ErrorResponse::new(ErrorCode::InternalError, err.to_string())
    }
}

/// Convert from serde_json errors
impl From<serde_json::Error> for ErrorResponse {
    fn from(err: serde_json::Error) -> Self {
        ErrorResponse::new(ErrorCode::SerializationError, err.to_string())
    }
}

/// Convert from UUID parse errors
impl From<uuid::Error> for ErrorResponse {
    fn from(err: uuid::Error) -> Self {
        ErrorResponse::new(ErrorCode::InvalidUuid, err.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn error_code_category_maps_ranges() {
        assert_eq!(ErrorCode::InvalidUuid.category(), ErrorCategory::Validation);
        assert_eq!(ErrorCode::MeetingNotFound.category(), ErrorCategory::NotFound);
        assert_eq!(ErrorCode::PermissionDenied.category(), ErrorCategory::Permission);
        assert_eq!(ErrorCode::RateLimited.category(), ErrorCategory::ResourceExhausted);
        assert_eq!(ErrorCode::DatabaseError.category(), ErrorCategory::Internal);
        assert_eq!(ErrorCode::AudioDeviceError.category(), ErrorCategory::External);
        assert_eq!(
            ErrorCode::ContractVersionMismatch.category(),
            ErrorCategory::VersionMismatch
        );
        assert_eq!(ErrorCode::OperationCancelled.category(), ErrorCategory::Cancelled);
        assert_eq!(ErrorCode::NotImplemented.category(), ErrorCategory::NotImplemented);
    }

    #[test]
    fn error_code_default_severity() {
        assert_eq!(ErrorCode::InvalidInput.default_severity(), ErrorSeverity::Warning);
        assert_eq!(ErrorCode::InternalError.default_severity(), ErrorSeverity::Critical);
        assert_eq!(ErrorCode::OperationCancelled.default_severity(), ErrorSeverity::Info);
    }

    #[test]
    fn error_response_new_sets_taxonomy() {
        let err = ErrorResponse::new(ErrorCode::RateLimited, "slow down");
        assert_eq!(err.category, ErrorCategory::ResourceExhausted);
        assert_eq!(err.severity, ErrorSeverity::Error);
        assert!(err.recoverable);
        assert_eq!(err.contract_version, CONTRACT_VERSION);
        assert!(err.details.is_none());
        assert!(err.retry_after_ms.is_none());
    }

    #[test]
    fn error_response_recoverable_is_false_for_internal() {
        let err = ErrorResponse::new(ErrorCode::DatabaseError, "db down");
        assert!(!err.recoverable);
    }

    #[test]
    fn error_response_builders() {
        let err = ErrorResponse::new(ErrorCode::InvalidInput, "bad")
            .with_details(serde_json::json!({"field": "x"}))
            .with_recoverable(true)
            .with_retry_after(1000)
            .with_severity(ErrorSeverity::Critical);
        assert_eq!(err.details, Some(serde_json::json!({"field": "x"})));
        assert!(err.recoverable);
        assert_eq!(err.retry_after_ms, Some(1000));
        assert_eq!(err.severity, ErrorSeverity::Critical);
    }

    #[test]
    fn from_local_scribe_error_maps_codes() {
        use localscribe_core::LocalScribeError;
        let err: ErrorResponse = LocalScribeError::InvalidInput("nope".into()).into();
        assert_eq!(err.code, ErrorCode::ValidationFailed);
        assert_eq!(err.category, ErrorCategory::Validation);

        let err: ErrorResponse = LocalScribeError::ModelNotFound("m".into()).into();
        assert_eq!(err.code, ErrorCode::ModelNotFound);
        assert_eq!(err.category, ErrorCategory::NotFound);
    }

    #[test]
    fn correlation_id_display_and_roundtrip() {
        let cid = CorrelationId::from_string("abc-123".to_string());
        assert_eq!(cid.to_string(), "abc-123");
        let json = serde_json::to_string(&cid).unwrap();
        let back: CorrelationId = serde_json::from_str(&json).unwrap();
        assert_eq!(back, cid);
    }
}
