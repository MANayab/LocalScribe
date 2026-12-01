//! Tauri command handlers for the IPC contract
//!
//! This module defines the command handler traits and registration functions.
//! Actual implementations are provided by the application layer (tauri-bridge replacement).

use crate::dto::*;
use crate::error::IpcResult;
use crate::events::*;
use localscribe_core::MeetingId;
use tauri::{AppHandle, Emitter};
use uuid::Uuid;

/// State for command handlers - to be implemented by the application
pub trait CommandState: Send + Sync + 'static {
    // Recording commands
    fn start_recording(
        &self,
        request: StartRecordingRequest,
    ) -> impl std::future::Future<Output = IpcResult<StartRecordingResponse>> + Send;
    fn stop_recording(
        &self,
        request: StopRecordingRequest,
    ) -> impl std::future::Future<Output = IpcResult<StopRecordingResponse>> + Send;
    fn get_recording_status(
        &self,
        meeting_id: String,
    ) -> impl std::future::Future<Output = IpcResult<RecordingStatus>> + Send;

    // Meeting commands
    fn list_meetings(
        &self,
        request: ListMeetingsRequest,
    ) -> impl std::future::Future<Output = IpcResult<ListMeetingsResponse>> + Send;
    fn get_meeting(
        &self,
        request: GetMeetingRequest,
    ) -> impl std::future::Future<Output = IpcResult<GetMeetingResponse>> + Send;
    fn update_meeting(
        &self,
        request: UpdateMeetingRequest,
    ) -> impl std::future::Future<Output = IpcResult<GetMeetingResponse>> + Send;
    fn delete_meeting(
        &self,
        request: DeleteMeetingRequest,
    ) -> impl std::future::Future<Output = IpcResult<DeleteMeetingResponse>> + Send;

    // Transcript commands
    fn get_transcript(
        &self,
        request: GetTranscriptRequest,
    ) -> impl std::future::Future<Output = IpcResult<GetTranscriptResponse>> + Send;

    // Extraction commands
    fn run_extraction(
        &self,
        request: RunExtractionRequest,
    ) -> impl std::future::Future<Output = IpcResult<RunExtractionResponse>> + Send;
    fn get_extraction(
        &self,
        request: GetExtractionRequest,
    ) -> impl std::future::Future<Output = IpcResult<GetExtractionResponse>> + Send;

    // Model commands
    fn list_models(
        &self,
        request: ListModelsRequest,
    ) -> impl std::future::Future<Output = IpcResult<ListModelsResponse>> + Send;
    fn import_model(
        &self,
        request: ImportModelRequest,
    ) -> impl std::future::Future<Output = IpcResult<ImportModelResponse>> + Send;
    fn delete_model(
        &self,
        request: DeleteModelRequest,
    ) -> impl std::future::Future<Output = IpcResult<()>> + Send;

    // Settings commands
    fn get_settings(
        &self,
        request: GetSettingsRequest,
    ) -> impl std::future::Future<Output = IpcResult<GetSettingsResponse>> + Send;
    fn update_settings(
        &self,
        request: UpdateSettingsRequest,
    ) -> impl std::future::Future<Output = IpcResult<UpdateSettingsResponse>> + Send;

    // Export commands
    fn export_meeting(
        &self,
        request: ExportMeetingRequest,
    ) -> impl std::future::Future<Output = IpcResult<ExportMeetingResponse>> + Send;

    // Operation commands
    fn start_operation(
        &self,
        request: StartOperationRequest,
    ) -> impl std::future::Future<Output = IpcResult<StartOperationResponse>> + Send;
    fn get_operation(
        &self,
        request: GetOperationRequest,
    ) -> impl std::future::Future<Output = IpcResult<GetOperationResponse>> + Send;
    fn cancel_operation(
        &self,
        request: CancelOperationRequest,
    ) -> impl std::future::Future<Output = IpcResult<()>> + Send;

    // Health/Info commands
    fn health(
        &self,
        _request: (),
    ) -> impl std::future::Future<Output = IpcResult<HealthResponse>> + Send;
    fn contract_info(
        &self,
        _request: (),
    ) -> impl std::future::Future<Output = IpcResult<ContractInfoResponse>> + Send;

    // Audio device commands
    fn list_audio_devices(
        &self,
        request: ListAudioDevicesRequest,
    ) -> impl std::future::Future<Output = IpcResult<ListAudioDevicesResponse>> + Send;

    // Search commands
    fn search_meetings(
        &self,
        request: SearchMeetingsRequest,
    ) -> impl std::future::Future<Output = IpcResult<SearchMeetingsResponse>> + Send;

    // Speaker commands
    fn list_speakers(
        &self,
        request: ListSpeakersRequest,
    ) -> impl std::future::Future<Output = IpcResult<ListSpeakersResponse>> + Send;
    fn rename_speaker(
        &self,
        request: RenameSpeakerRequest,
    ) -> impl std::future::Future<Output = IpcResult<RenameSpeakerResponse>> + Send;
}

/// Event emitter trait for backend -> frontend events
pub trait EventEmitter: Send + Sync + 'static {
    fn emit_recording_started(
        &self,
        meeting_id: MeetingId,
        device_id: Option<String>,
        sample_rate: u32,
        channels: u16,
    ) -> anyhow::Result<()>;
    fn emit_transcript_segment(
        &self,
        meeting_id: MeetingId,
        segment: &localscribe_core::TranscriptSegment,
        segment_index: u32,
        is_final: bool,
    ) -> anyhow::Result<()>;
    fn emit_recording_stopped(
        &self,
        meeting_id: MeetingId,
        duration_ms: u64,
        total_segments: u32,
        total_speakers: u32,
    ) -> anyhow::Result<()>;
    fn emit_extraction_started(
        &self,
        meeting_id: MeetingId,
        extraction_id: Uuid,
        model_tier: localscribe_core::ModelTier,
    ) -> anyhow::Result<()>;
    fn emit_extraction_progress(
        &self,
        meeting_id: MeetingId,
        extraction_id: Uuid,
        progress: f32,
        stage: &str,
        message: Option<String>,
    ) -> anyhow::Result<()>;
    fn emit_extraction_completed(
        &self,
        meeting_id: MeetingId,
        extraction_id: Uuid,
        processing_time_ms: u64,
    ) -> anyhow::Result<()>;
    fn emit_extraction_failed(
        &self,
        meeting_id: MeetingId,
        extraction_id: Uuid,
        error: crate::ErrorResponse,
    ) -> anyhow::Result<()>;
    fn emit_operation_progress(
        &self,
        operation: crate::dto::OperationProgress,
    ) -> anyhow::Result<()>;
    fn emit_meeting_created(&self, meeting: &localscribe_core::MeetingRecord)
        -> anyhow::Result<()>;
    fn emit_meeting_updated(
        &self,
        meeting_id: MeetingId,
        changes: std::collections::HashMap<String, serde_json::Value>,
    ) -> anyhow::Result<()>;
    fn emit_meeting_deleted(&self, meeting_id: MeetingId) -> anyhow::Result<()>;
    fn emit_settings_changed(
        &self,
        settings: &Settings,
        changed_fields: Vec<String>,
    ) -> anyhow::Result<()>;
    fn emit_model_imported(&self, model: &ModelInfo) -> anyhow::Result<()>;
    fn emit_model_deleted(&self, model_id: &str) -> anyhow::Result<()>;
    fn emit_error(
        &self,
        error: crate::ErrorResponse,
        context: Option<String>,
    ) -> anyhow::Result<()>;
}

/// Default event emitter implementation using Tauri AppHandle
pub struct TauriEventEmitter {
    app: AppHandle,
    sequence: std::sync::atomic::AtomicU64,
}

impl TauriEventEmitter {
    pub fn new(app: AppHandle) -> Self {
        Self {
            app,
            sequence: std::sync::atomic::AtomicU64::new(0),
        }
    }

    fn next_sequence(&self) -> u64 {
        self.sequence
            .fetch_add(1, std::sync::atomic::Ordering::SeqCst)
    }
}

impl EventEmitter for TauriEventEmitter {
    fn emit_recording_started(
        &self,
        meeting_id: MeetingId,
        device_id: Option<String>,
        sample_rate: u32,
        channels: u16,
    ) -> anyhow::Result<()> {
        let event = RecordingStartedEvent {
            meeting_id: meeting_id.to_string(),
            device_id,
            sample_rate,
            channels,
        };
        let envelope =
            EventEnvelope::new(event_names::RECORDING_STARTED, event, self.next_sequence());
        self.app.emit(event_names::RECORDING_STARTED, &envelope)?;
        Ok(())
    }

    fn emit_transcript_segment(
        &self,
        meeting_id: MeetingId,
        segment: &localscribe_core::TranscriptSegment,
        segment_index: u32,
        is_final: bool,
    ) -> anyhow::Result<()> {
        let event = TranscriptSegmentEvent {
            meeting_id: meeting_id.to_string(),
            segment: segment.clone(),
            segment_index,
            is_final,
        };
        let envelope =
            EventEnvelope::new(event_names::TRANSCRIPT_SEGMENT, event, self.next_sequence());
        self.app.emit(event_names::TRANSCRIPT_SEGMENT, &envelope)?;
        Ok(())
    }

    fn emit_recording_stopped(
        &self,
        meeting_id: MeetingId,
        duration_ms: u64,
        total_segments: u32,
        total_speakers: u32,
    ) -> anyhow::Result<()> {
        let event = RecordingStoppedEvent {
            meeting_id: meeting_id.to_string(),
            duration_ms,
            total_segments,
            total_speakers,
        };
        let envelope =
            EventEnvelope::new(event_names::RECORDING_STOPPED, event, self.next_sequence());
        self.app.emit(event_names::RECORDING_STOPPED, &envelope)?;
        Ok(())
    }

    fn emit_extraction_started(
        &self,
        meeting_id: MeetingId,
        extraction_id: Uuid,
        model_tier: localscribe_core::ModelTier,
    ) -> anyhow::Result<()> {
        let event = ExtractionStartedEvent {
            meeting_id: meeting_id.to_string(),
            extraction_id: extraction_id.to_string(),
            model_tier,
        };
        let envelope =
            EventEnvelope::new(event_names::EXTRACTION_STARTED, event, self.next_sequence());
        self.app.emit(event_names::EXTRACTION_STARTED, &envelope)?;
        Ok(())
    }

    fn emit_extraction_progress(
        &self,
        meeting_id: MeetingId,
        extraction_id: Uuid,
        progress: f32,
        stage: &str,
        message: Option<String>,
    ) -> anyhow::Result<()> {
        let event = ExtractionProgressEvent {
            meeting_id: meeting_id.to_string(),
            extraction_id: extraction_id.to_string(),
            progress,
            stage: stage.to_string(),
            message,
        };
        let envelope = EventEnvelope::new(
            event_names::EXTRACTION_PROGRESS,
            event,
            self.next_sequence(),
        );
        self.app.emit(event_names::EXTRACTION_PROGRESS, &envelope)?;
        Ok(())
    }

    fn emit_extraction_completed(
        &self,
        meeting_id: MeetingId,
        extraction_id: Uuid,
        processing_time_ms: u64,
    ) -> anyhow::Result<()> {
        let event = ExtractionCompletedEvent {
            meeting_id: meeting_id.to_string(),
            extraction_id: extraction_id.to_string(),
            processing_time_ms,
        };
        let envelope = EventEnvelope::new(
            event_names::EXTRACTION_COMPLETED,
            event,
            self.next_sequence(),
        );
        self.app
            .emit(event_names::EXTRACTION_COMPLETED, &envelope)?;
        Ok(())
    }

    fn emit_extraction_failed(
        &self,
        meeting_id: MeetingId,
        extraction_id: Uuid,
        error: crate::ErrorResponse,
    ) -> anyhow::Result<()> {
        let event = ExtractionFailedEvent {
            meeting_id: meeting_id.to_string(),
            extraction_id: extraction_id.to_string(),
            error,
        };
        let envelope =
            EventEnvelope::new(event_names::EXTRACTION_FAILED, event, self.next_sequence());
        self.app.emit(event_names::EXTRACTION_FAILED, &envelope)?;
        Ok(())
    }

    fn emit_operation_progress(
        &self,
        operation: crate::dto::OperationProgress,
    ) -> anyhow::Result<()> {
        let event = OperationProgressEvent {
            operation_id: operation.operation_id.clone(),
            operation_type: operation.operation_type,
            meeting_id: None, // OperationProgress does not carry the associated meeting id
            progress: operation.progress,
            status: operation.status,
            message: operation.message.clone(),
        };
        let envelope =
            EventEnvelope::new(event_names::OPERATION_PROGRESS, event, self.next_sequence());
        self.app.emit(event_names::OPERATION_PROGRESS, &envelope)?;
        Ok(())
    }

    fn emit_meeting_created(
        &self,
        meeting: &localscribe_core::MeetingRecord,
    ) -> anyhow::Result<()> {
        let event = MeetingCreatedEvent {
            meeting: meeting.clone(),
        };
        let envelope =
            EventEnvelope::new(event_names::MEETING_CREATED, event, self.next_sequence());
        self.app.emit(event_names::MEETING_CREATED, &envelope)?;
        Ok(())
    }

    fn emit_meeting_updated(
        &self,
        meeting_id: MeetingId,
        changes: std::collections::HashMap<String, serde_json::Value>,
    ) -> anyhow::Result<()> {
        let event = MeetingUpdatedEvent {
            meeting_id: meeting_id.to_string(),
            changes,
        };
        let envelope =
            EventEnvelope::new(event_names::MEETING_UPDATED, event, self.next_sequence());
        self.app.emit(event_names::MEETING_UPDATED, &envelope)?;
        Ok(())
    }

    fn emit_meeting_deleted(&self, meeting_id: MeetingId) -> anyhow::Result<()> {
        let event = MeetingDeletedEvent {
            meeting_id: meeting_id.to_string(),
        };
        let envelope =
            EventEnvelope::new(event_names::MEETING_DELETED, event, self.next_sequence());
        self.app.emit(event_names::MEETING_DELETED, &envelope)?;
        Ok(())
    }

    fn emit_settings_changed(
        &self,
        settings: &Settings,
        changed_fields: Vec<String>,
    ) -> anyhow::Result<()> {
        let event = SettingsChangedEvent {
            settings: settings.clone(),
            changed_fields,
        };
        let envelope =
            EventEnvelope::new(event_names::SETTINGS_CHANGED, event, self.next_sequence());
        self.app.emit(event_names::SETTINGS_CHANGED, &envelope)?;
        Ok(())
    }

    fn emit_model_imported(&self, model: &ModelInfo) -> anyhow::Result<()> {
        let event = ModelImportedEvent {
            model: model.clone(),
        };
        let envelope = EventEnvelope::new(event_names::MODEL_IMPORTED, event, self.next_sequence());
        self.app.emit(event_names::MODEL_IMPORTED, &envelope)?;
        Ok(())
    }

    fn emit_model_deleted(&self, model_id: &str) -> anyhow::Result<()> {
        let event = ModelDeletedEvent {
            model_id: model_id.to_string(),
        };
        let envelope = EventEnvelope::new(event_names::MODEL_DELETED, event, self.next_sequence());
        self.app.emit(event_names::MODEL_DELETED, &envelope)?;
        Ok(())
    }

    fn emit_error(
        &self,
        error: crate::ErrorResponse,
        context: Option<String>,
    ) -> anyhow::Result<()> {
        let event = ErrorOccurredEvent {
            error,
            context,
            timestamp: chrono::Utc::now().to_rfc3339(),
        };
        let envelope = EventEnvelope::new(event_names::ERROR_OCCURRED, event, self.next_sequence());
        self.app.emit(event_names::ERROR_OCCURRED, &envelope)?;
        Ok(())
    }
}

/// Validation helpers for command inputs
pub mod validation {
    use crate::dto::*;
    use crate::error::{ErrorCode, ErrorResponse, IpcResult};
    use uuid::Uuid;

    pub fn validate_uuid(uuid_str: &str, field_name: &str) -> IpcResult<Uuid> {
        Uuid::parse_str(uuid_str).map_err(|_| {
            ErrorResponse::new(
                ErrorCode::InvalidUuid,
                format!("Invalid UUID format for {}: {}", field_name, uuid_str),
            )
        })
    }

    pub fn validate_pagination(page: u32, page_size: u32) -> IpcResult<()> {
        if page == 0 {
            return Err(ErrorResponse::new(
                ErrorCode::InvalidPagination,
                "page must be >= 1",
            ));
        }
        if page_size == 0 {
            return Err(ErrorResponse::new(
                ErrorCode::InvalidPagination,
                "page_size must be >= 1",
            ));
        }
        if page_size > 100 {
            return Err(ErrorResponse::new(
                ErrorCode::InvalidPagination,
                "page_size must be <= 100",
            ));
        }
        Ok(())
    }

    pub fn validate_not_empty(value: &str, field_name: &str) -> IpcResult<()> {
        if value.trim().is_empty() {
            return Err(ErrorResponse::new(
                ErrorCode::InvalidInput,
                format!("{} cannot be empty", field_name),
            ));
        }
        Ok(())
    }

    pub fn validate_text_length(text: &str, max_chars: usize, field_name: &str) -> IpcResult<()> {
        // D2: Use grapheme cluster counting
        let grapheme_count =
            unicode_segmentation::UnicodeSegmentation::graphemes(text, true).count();
        if grapheme_count > max_chars {
            return Err(ErrorResponse::new(
                ErrorCode::TextTooLong,
                format!(
                    "{} exceeds maximum {} graphemes (got {})",
                    field_name, max_chars, grapheme_count
                ),
            ));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::validation::*;
    use crate::error::ErrorCode;

    #[test]
    fn validate_uuid_accepts_valid() {
        assert!(validate_uuid("550e8400-e29b-41d4-a716-446655440000", "id").is_ok());
        assert!(validate_uuid("00000000-0000-0000-0000-000000000000", "id").is_ok());
    }

    #[test]
    fn validate_uuid_rejects_invalid() {
        let err = validate_uuid("not-a-uuid", "id").unwrap_err();
        assert_eq!(err.code, ErrorCode::InvalidUuid);
        assert!(err.message.contains("id"));

        let err = validate_uuid("", "id").unwrap_err();
        assert_eq!(err.code, ErrorCode::InvalidUuid);

        let err = validate_uuid("123", "id").unwrap_err();
        assert_eq!(err.code, ErrorCode::InvalidUuid);
    }

    #[test]
    fn validate_pagination_accepts_valid() {
        assert!(validate_pagination(1, 1).is_ok());
        assert!(validate_pagination(1, 20).is_ok());
        assert!(validate_pagination(5, 100).is_ok());
        assert!(validate_pagination(100, 100).is_ok());
    }

    #[test]
    fn validate_pagination_rejects_page_zero() {
        let err = validate_pagination(0, 20).unwrap_err();
        assert_eq!(err.code, ErrorCode::InvalidPagination);
        assert!(err.message.contains("page must be >= 1"));
    }

    #[test]
    fn validate_pagination_rejects_page_size_zero() {
        let err = validate_pagination(1, 0).unwrap_err();
        assert_eq!(err.code, ErrorCode::InvalidPagination);
        assert!(err.message.contains("page_size must be >= 1"));
    }

    #[test]
    fn validate_pagination_rejects_page_size_over_100() {
        let err = validate_pagination(1, 101).unwrap_err();
        assert_eq!(err.code, ErrorCode::InvalidPagination);
        assert!(err.message.contains("page_size must be <= 100"));
    }

    #[test]
    fn validate_not_empty_accepts_non_empty() {
        assert!(validate_not_empty("hello", "field").is_ok());
        assert!(validate_not_empty("  hi  ", "field").is_ok()); // trimmed but not empty
    }

    #[test]
    fn validate_not_empty_rejects_empty() {
        let err = validate_not_empty("", "field").unwrap_err();
        assert_eq!(err.code, ErrorCode::InvalidInput);
        assert!(err.message.contains("field"));

        let err = validate_not_empty("   ", "field").unwrap_err();
        assert_eq!(err.code, ErrorCode::InvalidInput);
    }

    #[test]
    fn validate_text_length_accepts_within_limit() {
        assert!(validate_text_length("hello", 10, "field").is_ok());
        assert!(validate_text_length("", 10, "field").is_ok());
    }

    #[test]
    fn validate_text_length_rejects_over_limit_ascii() {
        let err = validate_text_length("hello world", 10, "field").unwrap_err();
        assert_eq!(err.code, ErrorCode::TextTooLong);
        assert!(err.message.contains("field"));
        assert!(err.message.contains("11")); // 11 graphemes
    }

    #[test]
    fn validate_text_length_counts_graphemes_d2() {
        // "e\u{301}" is é as two codepoints but one grapheme
        assert!(validate_text_length("caf\u{e9}", 4, "field").is_ok()); // 4 graphemes: c a f é
        assert!(validate_text_length("e\u{301}", 1, "field").is_ok()); // 1 grapheme
        let err = validate_text_length("e\u{301}", 0, "field").unwrap_err();
        assert_eq!(err.code, ErrorCode::TextTooLong);

        // Emoji: 👨‍👩‍👧‍👦 is one grapheme (family emoji)
        assert!(validate_text_length("👨‍👩‍👧‍👦", 1, "field").is_ok());
        let err = validate_text_length("👨‍👩‍👧‍👦x", 1, "field").unwrap_err();
        assert_eq!(err.code, ErrorCode::TextTooLong);
    }
}
