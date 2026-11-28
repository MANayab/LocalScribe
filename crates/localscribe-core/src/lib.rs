//! LocalScribe core types and shared utilities.
//!
//! # Forbidden Types (SPEC §2.4-2.5)
//!
//! The following types MUST NOT be exported from this crate. Compile-fail doctests
//! verify they are not accessible. If any forbidden type is added to the public API,
//! the corresponding doctest will fail to compile (the `use` will succeed when it should fail).
//!
//! Forbidden types:
//! - ExtractionRequest, ExtractionSegment, ExtractionSpeaker, TranscriptionResult
//! - AppConfig, AudioConfig, VadConfig, LlmConfig, DatabaseConfig
//! - UIPreferences, Theme, AccentColor, FontSize, PathConfig, PrivacyConfig, ModelConfig
//!
//! ```compile_fail
//! use localscribe_core::ExtractionRequest;
//! ```
//!
//! ```compile_fail
//! use localscribe_core::ExtractionSegment;
//! ```
//!
//! ```compile_fail
//! use localscribe_core::ExtractionSpeaker;
//! ```
//!
//! ```compile_fail
//! use localscribe_core::TranscriptionResult;
//! ```
//!
//! ```compile_fail
//! use localscribe_core::AppConfig;
//! ```
//!
//! ```compile_fail
//! use localscribe_core::AudioConfig;
//! ```
//!
//! ```compile_fail
//! use localscribe_core::VadConfig;
//! ```
//!
//! ```compile_fail
//! use localscribe_core::LlmConfig;
//! ```
//!
//! ```compile_fail
//! use localscribe_core::DatabaseConfig;
//! ```
//!
//! ```compile_fail
//! use localscribe_core::UIPreferences;
//! ```
//!
//! ```compile_fail
//! use localscribe_core::Theme;
//! ```
//!
//! ```compile_fail
//! use localscribe_core::AccentColor;
//! ```
//!
//! ```compile_fail
//! use localscribe_core::FontSize;
//! ```
//!
//! ```compile_fail
//! use localscribe_core::PathConfig;
//! ```
//!
//! ```compile_fail
//! use localscribe_core::PrivacyConfig;
//! ```
//!
//! ```compile_fail
//! use localscribe_core::ModelConfig;
//! ```

pub mod error;
pub mod extraction;
pub mod meeting;
pub mod transcript;

pub use error::{LocalScribeError, Result};
pub use extraction::{
    validate_evidence, EvidenceError, ExtractionOutput, ExtractionValidationError, ModelTier,
};
pub use meeting::{
    ActionItem, ActionItemStatus, Certainty, Decision, EvidenceSpan, MeetingId, MeetingRecord,
    MeetingStatus, Speaker, SpeakerId, Topic,
};
pub use transcript::{TranscriptSegment, WordTimestamp};

#[cfg(test)]
mod tests;
