//! LocalScribe IPC Contract
//!
//! This crate provides the typed, serializable IPC contract for LocalScribe.
//! It defines all DTOs, commands, events, and error types used for communication
//! between the Tauri frontend and Rust backend.
//!
//! Key design decisions per owner decisions D1-D10:
//! - D1: snake_case enum variants for wire format
//! - D2: grapheme cluster counting for text length limits
//! - D3: array-index EvidenceSpan for MVP (documented deviation from SPEC UUID)
//! - D4: mic-only audio capture
//! - D5: Whisper.cpp/WebRTC VAD conditional
//! - D6: user-import models only
//! - D7: custom primitives (MeetingId, SpeakerId, etc.)
//! - D8: separate CSP (no inline scripts/styles)
//! - D9: local crash logs only
//! - D10: phase-gated development

pub mod commands;
pub mod contract;
pub mod dto;
pub mod error;
pub mod events;
pub mod schema;
pub mod version;

// Re-export core types for convenience
pub use localscribe_core::{
    ActionItem, ActionItemStatus, Certainty, Decision, EvidenceSpan, ExtractionOutput, MeetingId,
    MeetingRecord, MeetingStatus, ModelTier, SpeakerId, Topic, TranscriptSegment, WordTimestamp,
};

pub use error::{CorrelationId, ErrorCategory, ErrorCode, ErrorResponse, ErrorSeverity, IpcResult};

/// Contract version constant - single source of truth
pub const CONTRACT_VERSION: &str = env!("CARGO_PKG_VERSION");

/// Generate all JSON schemas for the contract
pub fn generate_schemas(output_dir: &str) -> anyhow::Result<()> {
    schema::generate_all_schemas(output_dir)
}

/// Generate TypeScript declarations from JSON schemas
pub fn generate_typescript(schema_dir: &str, output_dir: &str) -> anyhow::Result<Vec<String>> {
    schema::generate_all_typescript(schema_dir, output_dir)
}
