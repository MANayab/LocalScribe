//! Data Transfer Objects (DTOs) for the IPC contract
//!
//! All wire-format types for commands, responses, and events.
//! Uses camelCase for struct fields, snake_case for enum variants (D1).

use crate::CONTRACT_VERSION;
use localscribe_core::{
    ActionItem, ActionItemStatus, Certainty, Decision, EvidenceSpan, ExtractionOutput, MeetingId,
    MeetingRecord, MeetingStatus, ModelTier, SpeakerId, Topic, TranscriptSegment, WordTimestamp,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use uuid::Uuid;

/// ============================================================================
/// Recording DTOs
/// ============================================================================

/// Audio source type - mic only per D4
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum RecordingSource {
    Mic,
}

/// Request to start recording
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct StartRecordingRequest {
    pub device_id: Option<String>,
    #[serde(default = "default_recording_source")]
    pub source: RecordingSource,
}

fn default_recording_source() -> RecordingSource {
    RecordingSource::Mic
}

/// Response from starting a recording
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct StartRecordingResponse {
    pub meeting_id: String, // UUID string (MeetingId)
}

/// Request to stop recording
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct StopRecordingRequest {
    pub meeting_id: String, // UUID string (MeetingId)
}

/// Response from stopping a recording
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct StopRecordingResponse {
    pub meeting_id: String,
    pub duration_ms: u64,
}

/// Recording status for polling
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct RecordingStatus {
    pub meeting_id: String,
    pub is_recording: bool,
    pub duration_ms: u64,
    pub current_segment_index: Option<u32>,
}

/// ============================================================================
/// Meeting DTOs
/// ============================================================================

/// Request to list meetings with pagination
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ListMeetingsRequest {
    #[serde(default = "default_page")]
    pub page: u32,
    #[serde(default = "default_page_size")]
    pub page_size: u32,
    pub status_filter: Option<MeetingStatus>,
}

fn default_page() -> u32 {
    1
}

fn default_page_size() -> u32 {
    20
}

/// Meeting summary for list views
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct MeetingSummary {
    pub id: String, // UUID string (MeetingId)
    pub title: String,
    pub status: MeetingStatus,
    pub created_at: String, // ISO 8601 datetime
    pub updated_at: String, // ISO 8601 datetime
    pub duration_ms: u64,
    pub segment_count: u32,
    pub speaker_count: u32,
}

/// Response for listing meetings
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ListMeetingsResponse {
    pub meetings: Vec<MeetingSummary>,
    pub total: u64,
    pub page: u32,
    pub page_size: u32,
}

/// Request to get a single meeting
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct GetMeetingRequest {
    pub meeting_id: String, // UUID string (MeetingId)
}

/// Response for getting a meeting
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct GetMeetingResponse {
    pub meeting: MeetingRecord,
}

/// Request to update meeting metadata
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct UpdateMeetingRequest {
    pub meeting_id: String,
    pub title: Option<String>,
    pub summary: Option<String>,
}

/// Request to delete a meeting
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct DeleteMeetingRequest {
    pub meeting_id: String,
}

/// Response for delete operation
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct DeleteMeetingResponse {
    pub meeting_id: String,
    pub deleted: bool,
}

/// ============================================================================
/// Transcript DTOs
/// ============================================================================

/// Request to get transcript segments
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct GetTranscriptRequest {
    pub meeting_id: String,
    #[serde(default)]
    pub start_index: u32,
    #[serde(default = "default_segment_limit")]
    pub limit: u32,
}

fn default_segment_limit() -> u32 {
    100
}

/// Response with transcript segments
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct GetTranscriptResponse {
    pub meeting_id: String,
    pub segments: Vec<TranscriptSegment>,
    pub total_segments: u32,
}

/// ============================================================================
/// Extraction DTOs
/// ============================================================================

/// Request to run extraction
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct RunExtractionRequest {
    pub meeting_id: String,
    #[serde(default = "default_model_tier")]
    pub model_tier: ModelTier,
    pub language: Option<String>,
}

fn default_model_tier() -> ModelTier {
    ModelTier::Base
}

/// Response from running extraction
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct RunExtractionResponse {
    pub meeting_id: String,
    pub extraction_id: String, // UUID for this extraction run
    pub status: ExtractionStatus,
}

/// Extraction status
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ExtractionStatus {
    Pending,
    Running,
    Completed,
    Failed,
}

/// Request to get extraction result
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct GetExtractionRequest {
    pub meeting_id: String,
    pub extraction_id: Option<String>, // If None, get latest
}

/// Response with extraction output
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct GetExtractionResponse {
    pub meeting_id: String,
    pub extraction: ExtractionOutput,
}

/// ============================================================================
/// Model DTOs (per D6: user-import only, no downloader)
/// ============================================================================

/// Model information
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ModelInfo {
    pub id: String,
    pub name: String,
    pub tier: ModelTier,
    pub size_bytes: u64,
    pub parameter_count: String, // e.g., "7B", "1.5B"
    pub quantization: String,    // e.g., "q4_k_m", "q8_0"
    pub languages: Vec<String>,
    pub is_local: bool,
    pub path: Option<String>,
}

/// Request to list available models
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ListModelsRequest {
    pub tier_filter: Option<ModelTier>,
}

/// Response for listing models
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ListModelsResponse {
    pub models: Vec<ModelInfo>,
}

/// Request to import a model (user provides file)
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ImportModelRequest {
    pub file_path: String,
    pub tier: ModelTier,
}

/// Response from importing a model
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ImportModelResponse {
    pub model_id: String,
    pub model: ModelInfo,
}

/// Request to delete a model
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct DeleteModelRequest {
    pub model_id: String,
}

/// ============================================================================
/// Settings DTOs
/// ============================================================================

/// Audio settings
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct AudioSettings {
    pub device_id: Option<String>,
    pub vad_sensitivity: f32, // 0.0 - 1.0
    pub sample_rate: u32,
    pub channels: u16,
}

/// LLM settings
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct LlmSettings {
    pub model_tier: ModelTier,
    pub max_tokens: u32,
    pub temperature: f32,
    pub language: Option<String>,
}

/// Application settings
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct AppSettings {
    pub theme: String,    // "light", "dark", "system"
    pub language: String, // BCP 47 code
    pub auto_save: bool,
    pub telemetry_enabled: bool,
}

/// All settings combined
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct Settings {
    pub audio: AudioSettings,
    pub llm: LlmSettings,
    pub app: AppSettings,
}

/// Request to get settings
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct GetSettingsRequest {}

/// Response with all settings
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct GetSettingsResponse {
    pub settings: Settings,
}

/// Request to update settings (partial update)
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct UpdateSettingsRequest {
    pub audio: Option<AudioSettings>,
    pub llm: Option<LlmSettings>,
    pub app: Option<AppSettings>,
}

/// Response from updating settings
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct UpdateSettingsResponse {
    pub settings: Settings,
}

/// ============================================================================
/// Export DTOs
/// ============================================================================

/// Export format options
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ExportFormat {
    Json,
    Markdown,
    Pdf,
    Docx,
    Txt,
}

/// Export options
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ExportOptions {
    pub format: ExportFormat,
    pub include_transcript: bool,
    pub include_extraction: bool,
    pub include_metadata: bool,
    pub speaker_labels: bool,
    pub timestamps: bool,
}

/// Request to export meeting
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ExportMeetingRequest {
    pub meeting_id: String,
    pub options: ExportOptions,
}

/// Response from export
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ExportMeetingResponse {
    pub meeting_id: String,
    pub file_path: String,
    pub format: ExportFormat,
    pub size_bytes: u64,
}

/// ============================================================================
/// Operation DTOs (for long-running operations)
/// ============================================================================

/// Operation type
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum OperationType {
    Extraction,
    Export,
    ModelImport,
    Transcription,
}

/// Operation status
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum OperationStatus {
    Pending,
    Running,
    Completed,
    Failed,
    Cancelled,
}

/// Operation progress
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct OperationProgress {
    pub operation_id: String, // UUID
    pub operation_type: OperationType,
    pub status: OperationStatus,
    pub progress: f32, // 0.0 - 1.0
    pub message: Option<String>,
    pub started_at: String, // ISO 8601
    pub updated_at: String, // ISO 8601
    pub completed_at: Option<String>,
    pub result: Option<serde_json::Value>,
    pub error: Option<String>,
}

/// Request to start an operation
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct StartOperationRequest {
    pub operation_type: OperationType,
    pub meeting_id: Option<String>,
    pub parameters: HashMap<String, serde_json::Value>,
}

/// Response from starting an operation
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct StartOperationResponse {
    pub operation_id: String,
}

/// Request to get operation status
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct GetOperationRequest {
    pub operation_id: String,
}

/// Response with operation progress
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct GetOperationResponse {
    pub operation: OperationProgress,
}

/// Request to cancel an operation
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct CancelOperationRequest {
    pub operation_id: String,
}

/// ============================================================================
/// Health/Info DTOs
/// ============================================================================

/// Health check response
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct HealthResponse {
    pub status: String,      // "healthy", "degraded", "unhealthy"
    pub version: String,     // Contract version
    pub api_version: String, // Major.Minor
    pub uptime_ms: u64,
    pub components: HashMap<String, ComponentHealth>,
}

/// Component health
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ComponentHealth {
    pub status: String, // "healthy", "degraded", "unhealthy"
    pub message: Option<String>,
    pub latency_ms: Option<u64>,
}

/// Contract info response (for handshake)
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ContractInfoResponse {
    pub contract_version: String,
    pub api_version: String,
    pub supported_features: Vec<String>,
    pub rust_version: String,
    pub build_timestamp: String,
}

/// Device info for audio input selection
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct AudioDeviceInfo {
    pub id: String,
    pub name: String,
    pub is_default: bool,
    pub is_input: bool,
    pub sample_rates: Vec<u32>,
    pub channels: u16,
}

/// Request to list audio devices
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ListAudioDevicesRequest {}

/// Response with audio devices
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ListAudioDevicesResponse {
    pub devices: Vec<AudioDeviceInfo>,
}

/// ============================================================================
/// Search DTOs
/// ============================================================================

/// Search request
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct SearchMeetingsRequest {
    pub query: String,
    #[serde(default = "default_page")]
    pub page: u32,
    #[serde(default = "default_page_size")]
    pub page_size: u32,
    pub status_filter: Option<MeetingStatus>,
    pub date_from: Option<String>, // ISO 8601
    pub date_to: Option<String>,   // ISO 8601
}

/// Search result item
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct SearchResult {
    pub meeting: MeetingSummary,
    pub matches: Vec<SearchMatch>,
}

/// Search match detail
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct SearchMatch {
    pub segment_index: u32,
    pub text: String,
    pub start_ms: u64,
    pub end_ms: u64,
    pub context_before: Option<String>,
    pub context_after: Option<String>,
}

/// Search response
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct SearchMeetingsResponse {
    pub results: Vec<SearchResult>,
    pub total: u64,
    pub query: String,
}

/// ============================================================================
/// Speaker DTOs
/// ============================================================================

/// Speaker info
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct SpeakerInfo {
    pub id: String,         // UUID string (SpeakerId)
    pub meeting_id: String, // UUID string (MeetingId)
    pub label: String,      // "Speaker 1", "John", etc.
    pub segment_count: u32,
    pub total_duration_ms: u64,
    pub first_spoke_at_ms: u64,
    pub last_spoke_at_ms: u64,
}

/// Request to list speakers for a meeting
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ListSpeakersRequest {
    pub meeting_id: String,
}

/// Response with speakers
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ListSpeakersResponse {
    pub speakers: Vec<SpeakerInfo>,
}

/// Request to rename a speaker
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct RenameSpeakerRequest {
    pub meeting_id: String,
    pub speaker_id: String,
    pub new_label: String,
}

/// Response from renaming speaker
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct RenameSpeakerResponse {
    pub speaker: SpeakerInfo,
}

/// ============================================================================
/// Contract types for command/event routing
/// ============================================================================

/// All command names as string constants
pub mod command_names {
    pub const START_RECORDING: &str = "start_recording";
    pub const STOP_RECORDING: &str = "stop_recording";
    pub const GET_RECORDING_STATUS: &str = "get_recording_status";
    pub const LIST_MEETINGS: &str = "list_meetings";
    pub const GET_MEETING: &str = "get_meeting";
    pub const UPDATE_MEETING: &str = "update_meeting";
    pub const DELETE_MEETING: &str = "delete_meeting";
    pub const GET_TRANSCRIPT: &str = "get_transcript";
    pub const RUN_EXTRACTION: &str = "run_extraction";
    pub const GET_EXTRACTION: &str = "get_extraction";
    pub const LIST_MODELS: &str = "list_models";
    pub const IMPORT_MODEL: &str = "import_model";
    pub const DELETE_MODEL: &str = "delete_model";
    pub const GET_SETTINGS: &str = "get_settings";
    pub const UPDATE_SETTINGS: &str = "update_settings";
    pub const EXPORT_MEETING: &str = "export_meeting";
    pub const START_OPERATION: &str = "start_operation";
    pub const GET_OPERATION: &str = "get_operation";
    pub const CANCEL_OPERATION: &str = "cancel_operation";
    pub const HEALTH: &str = "health";
    pub const CONTRACT_INFO: &str = "contract_info";
    pub const LIST_AUDIO_DEVICES: &str = "list_audio_devices";
    pub const SEARCH_MEETINGS: &str = "search_meetings";
    pub const LIST_SPEAKERS: &str = "list_speakers";
    pub const RENAME_SPEAKER: &str = "rename_speaker";
}

/// All event names as string constants
pub mod event_names {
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

    #[test]
    fn recording_source_mic_serializes_to_snake_case() {
        // D1: enum variants serialize to snake_case
        let source = RecordingSource::Mic;
        let json = serde_json::to_string(&source).unwrap();
        assert_eq!(json, "\"mic\"");
    }

    #[test]
    fn recording_source_mic_deserializes_from_snake_case() {
        let source: RecordingSource = serde_json::from_str("\"mic\"").unwrap();
        assert_eq!(source, RecordingSource::Mic);
    }

    #[test]
    fn start_recording_request_default_source_is_mic() {
        // Default source is Mic when omitted
        let json = r#"{"device_id": "dev-1"}"#;
        let req: StartRecordingRequest = serde_json::from_str(json).unwrap();
        assert_eq!(req.source, RecordingSource::Mic);
    }

    #[test]
    fn start_recording_request_explicit_source_works() {
        let json = r#"{"device_id": "dev-1", "source": "mic"}"#;
        let req: StartRecordingRequest = serde_json::from_str(json).unwrap();
        assert_eq!(req.source, RecordingSource::Mic);
        assert_eq!(req.device_id, Some("dev-1".to_string()));
    }

    #[test]
    fn list_meetings_request_default_page_and_page_size() {
        // Defaults: page=1, page_size=20
        let json = r#"{}"#;
        let req: ListMeetingsRequest = serde_json::from_str(json).unwrap();
        assert_eq!(req.page, 1);
        assert_eq!(req.page_size, 20);
        assert!(req.status_filter.is_none());
    }

    #[test]
    fn list_meetings_request_explicit_pagination() {
        let json = r#"{"page": 3, "page_size": 50, "status_filter": "summarized"}"#;
        let req: ListMeetingsRequest = serde_json::from_str(json).unwrap();
        assert_eq!(req.page, 3);
        assert_eq!(req.page_size, 50);
        assert_eq!(req.status_filter, Some(MeetingStatus::Summarized));
    }

    #[test]
    fn export_format_serializes_to_snake_case() {
        // D1: snake_case for enum variants
        let formats = [
            (ExportFormat::Json, "json"),
            (ExportFormat::Markdown, "markdown"),
            (ExportFormat::Pdf, "pdf"),
            (ExportFormat::Docx, "docx"),
            (ExportFormat::Txt, "txt"),
        ];
        for (variant, expected) in formats {
            let json = serde_json::to_string(&variant).unwrap();
            assert_eq!(json, format!("\"{expected}\""));
        }
    }

    #[test]
    fn operation_type_serializes_to_snake_case() {
        let types = [
            (OperationType::Extraction, "extraction"),
            (OperationType::Export, "export"),
            (OperationType::ModelImport, "model_import"),
            (OperationType::Transcription, "transcription"),
        ];
        for (variant, expected) in types {
            let json = serde_json::to_string(&variant).unwrap();
            assert_eq!(json, format!("\"{expected}\""));
        }
    }

    #[test]
    fn extraction_status_serializes_to_snake_case() {
        let statuses = [
            (ExtractionStatus::Pending, "pending"),
            (ExtractionStatus::Running, "running"),
            (ExtractionStatus::Completed, "completed"),
            (ExtractionStatus::Failed, "failed"),
        ];
        for (variant, expected) in statuses {
            let json = serde_json::to_string(&variant).unwrap();
            assert_eq!(json, format!("\"{expected}\""));
        }
    }

    #[test]
    fn operation_status_serializes_to_snake_case() {
        let statuses = [
            (OperationStatus::Pending, "pending"),
            (OperationStatus::Running, "running"),
            (OperationStatus::Completed, "completed"),
            (OperationStatus::Failed, "failed"),
            (OperationStatus::Cancelled, "cancelled"),
        ];
        for (variant, expected) in statuses {
            let json = serde_json::to_string(&variant).unwrap();
            assert_eq!(json, format!("\"{expected}\""));
        }
    }

    #[test]
    fn model_tier_serializes_to_snake_case() {
        // ModelTier comes from localscribe-core; verify snake_case
        let tiers = [
            (ModelTier::Tiny, "tiny"),
            (ModelTier::Base, "base"),
            (ModelTier::Small, "small"),
            (ModelTier::Advanced, "advanced"),
        ];
        for (variant, expected) in tiers {
            let json = serde_json::to_string(&variant).unwrap();
            assert_eq!(json, format!("\"{expected}\""));
        }
    }
}
