//! Event payloads for the IPC contract
//!
//! Defines all event types emitted by the backend to the frontend.
//! Uses the standard event envelope with correlation IDs and versioning.

use crate::{error::CorrelationId, CONTRACT_VERSION};
use localscribe_core::{
    MeetingId, MeetingRecord, MeetingStatus, ModelTier, SpeakerId, TranscriptSegment,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use uuid::Uuid;

/// Standard event envelope for all IPC events
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct EventEnvelope<T> {
    pub event: String, // Event name (e.g., "transcript_segment")
    pub payload: T,    // Event-specific payload
    pub correlation_id: CorrelationId,
    pub timestamp: String,        // ISO 8601 UTC
    pub contract_version: String, // Contract version
    pub sequence: u64,            // Monotonic sequence per session
}

/// ============================================================================
/// MVP Event Payloads (Phase 1)
/// ============================================================================

/// Event: recording_started
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct RecordingStartedEvent {
    pub meeting_id: String, // UUID string (MeetingId)
    pub device_id: Option<String>,
    pub sample_rate: u32,
    pub channels: u16,
}

/// Event: transcript_segment
///
/// Note: For MVP, EvidenceSpan references use array index (D3 deviation from SPEC UUID).
/// The segment index in the meeting's transcript array is used for evidence references.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct TranscriptSegmentEvent {
    pub meeting_id: String, // UUID string (MeetingId)
    pub segment: TranscriptSegment,
    pub segment_index: u32, // Array index for MVP evidence references (D3)
    pub is_final: bool,     // True if this is the final version of this segment
}

/// Event: recording_stopped
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct RecordingStoppedEvent {
    pub meeting_id: String, // UUID string (MeetingId)
    pub duration_ms: u64,
    pub total_segments: u32,
    pub total_speakers: u32,
}

/// Event: extraction_started
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ExtractionStartedEvent {
    pub meeting_id: String,    // UUID string (MeetingId)
    pub extraction_id: String, // UUID for this extraction run
    pub model_tier: ModelTier,
}

/// Event: extraction_progress
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ExtractionProgressEvent {
    pub meeting_id: String,
    pub extraction_id: String,
    pub progress: f32, // 0.0 - 1.0
    pub stage: String, // e.g., "preparing", "running", "validating"
    pub message: Option<String>,
}

/// Event: extraction_completed
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ExtractionCompletedEvent {
    pub meeting_id: String,
    pub extraction_id: String,
    pub processing_time_ms: u64,
}

/// Event: extraction_failed
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ExtractionFailedEvent {
    pub meeting_id: String,
    pub extraction_id: String,
    pub error: crate::ErrorResponse,
}

/// Event: operation_progress (generic long-running operation)
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct OperationProgressEvent {
    pub operation_id: String,
    pub operation_type: crate::dto::OperationType,
    pub meeting_id: Option<String>,
    pub progress: f32, // 0.0 - 1.0
    pub status: crate::dto::OperationStatus,
    pub message: Option<String>,
}

/// Event: meeting_created
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct MeetingCreatedEvent {
    pub meeting: MeetingRecord,
}

/// Event: meeting_updated
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct MeetingUpdatedEvent {
    pub meeting_id: String,
    pub changes: HashMap<String, serde_json::Value>, // Field -> new value
}

/// Event: meeting_deleted
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct MeetingDeletedEvent {
    pub meeting_id: String,
}

/// Event: settings_changed
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct SettingsChangedEvent {
    pub settings: crate::dto::Settings,
    pub changed_fields: Vec<String>, // Dot-notation paths, e.g., "audio.vad_sensitivity"
}

/// Event: model_imported
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ModelImportedEvent {
    pub model: crate::dto::ModelInfo,
}

/// Event: model_deleted
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ModelDeletedEvent {
    pub model_id: String,
}

/// Event: error_occurred
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ErrorOccurredEvent {
    pub error: crate::ErrorResponse,
    pub context: Option<String>, // e.g., command name, operation ID
    pub timestamp: String,       // ISO 8601
}

/// ============================================================================
/// Typed event envelope constructors
/// ============================================================================

impl<T> EventEnvelope<T> {
    pub fn new(event: impl Into<String>, payload: T, sequence: u64) -> Self {
        Self {
            event: event.into(),
            payload,
            correlation_id: CorrelationId::new(),
            timestamp: chrono::Utc::now().to_rfc3339(),
            contract_version: CONTRACT_VERSION.to_string(),
            sequence,
        }
    }

    pub fn with_correlation_id(mut self, correlation_id: CorrelationId) -> Self {
        self.correlation_id = correlation_id;
        self
    }
}

/// Convenience type aliases for common event envelopes
pub type RecordingStartedEnvelope = EventEnvelope<RecordingStartedEvent>;
pub type TranscriptSegmentEnvelope = EventEnvelope<TranscriptSegmentEvent>;
pub type RecordingStoppedEnvelope = EventEnvelope<RecordingStoppedEvent>;
pub type ExtractionStartedEnvelope = EventEnvelope<ExtractionStartedEvent>;
pub type ExtractionProgressEnvelope = EventEnvelope<ExtractionProgressEvent>;
pub type ExtractionCompletedEnvelope = EventEnvelope<ExtractionCompletedEvent>;
pub type ExtractionFailedEnvelope = EventEnvelope<ExtractionFailedEvent>;
pub type OperationProgressEnvelope = EventEnvelope<OperationProgressEvent>;
pub type MeetingCreatedEnvelope = EventEnvelope<MeetingCreatedEvent>;
pub type MeetingUpdatedEnvelope = EventEnvelope<MeetingUpdatedEvent>;
pub type MeetingDeletedEnvelope = EventEnvelope<MeetingDeletedEvent>;
pub type SettingsChangedEnvelope = EventEnvelope<SettingsChangedEvent>;
pub type ModelImportedEnvelope = EventEnvelope<ModelImportedEvent>;
pub type ModelDeletedEnvelope = EventEnvelope<ModelDeletedEvent>;
pub type ErrorOccurredEnvelope = EventEnvelope<ErrorOccurredEvent>;

/// All event names as constants (matching dto::event_names)
pub mod names {
    pub const RECORDING_STARTED: &str = "recording_started";
    pub const TRANSCRIPT_SEGMENT: &str = "transcript_segment";
    pub const RECORDING_STOPPED: &str = "recording_stopped";
    pub const EXTRACTION_STARTED: &str = "extraction_started";
    pub const EXTRACTION_PROGRESS: &str = "extraction_progress";
    pub const EXTRACTION_COMPLETED: &str = "extraction_completed";
    pub const EXTRACTION_FAILED: &str = "extraction_failed";
    pub const OPERATION_PROGRESS: &str = "operation_progress";
    pub const MEETING_CREATED: &str = "meeting_created";
    pub const MEETING_UPDATED: &str = "meeting_updated";
    pub const MEETING_DELETED: &str = "meeting_deleted";
    pub const SETTINGS_CHANGED: &str = "settings_changed";
    pub const MODEL_IMPORTED: &str = "model_imported";
    pub const MODEL_DELETED: &str = "model_deleted";
    pub const ERROR_OCCURRED: &str = "error_occurred";
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::CONTRACT_VERSION;

    #[test]
    fn envelope_new_sets_event_sequence_and_version() {
        let payload = RecordingStartedEvent {
            meeting_id: "m-1".to_string(),
            device_id: Some("d-1".to_string()),
            sample_rate: 48000,
            channels: 1,
        };
        let envelope = EventEnvelope::new(names::RECORDING_STARTED, payload, 7);
        assert_eq!(envelope.event, "recording_started");
        assert_eq!(envelope.sequence, 7);
        assert_eq!(envelope.contract_version, CONTRACT_VERSION);
        assert!(!envelope.timestamp.is_empty());
        assert!(!envelope.correlation_id.0.is_empty());
    }

    #[test]
    fn with_correlation_id_overrides_default() {
        let payload = MeetingDeletedEvent {
            meeting_id: "m-2".to_string(),
        };
        let cid = CorrelationId::from_string("fixed-cid".to_string());
        let envelope = EventEnvelope::new(names::MEETING_DELETED, payload, 1)
            .with_correlation_id(cid.clone());
        assert_eq!(envelope.correlation_id, cid);
    }

    #[test]
    fn envelope_round_trip_json_field_names() {
        let payload = RecordingStartedEvent {
            meeting_id: "m-3".to_string(),
            device_id: None,
            sample_rate: 44100,
            channels: 2,
        };
        let envelope =
            EventEnvelope::new(names::RECORDING_STARTED, payload, 5)
                .with_correlation_id(CorrelationId::from_string("cid".to_string()));
        let json = serde_json::to_string(&envelope).unwrap();
        // Wire format uses snake_case event name and the standard envelope fields.
        assert!(json.contains("\"event\":\"recording_started\""));
        assert!(json.contains("\"correlation_id\":\"cid\""));
        assert!(json.contains("\"sequence\":5"));
        assert!(json.contains("\"contract_version\":"));
        assert!(json.contains("\"meeting_id\":\"m-3\""));
        assert!(json.contains("\"sample_rate\":44100"));
        assert!(json.contains("\"channels\":2"));

        let parsed: EventEnvelope<RecordingStartedEvent> = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed.event, "recording_started");
        assert_eq!(parsed.payload.sample_rate, 44100);
        assert_eq!(parsed.sequence, 5);
    }

    #[test]
    fn event_names_match_dto_module() {
        assert_eq!(names::RECORDING_STARTED, crate::dto::event_names::RECORDING_STARTED);
        assert_eq!(names::ERROR_OCCURRED, crate::dto::event_names::ERROR_OCCURRED);
    }
}
