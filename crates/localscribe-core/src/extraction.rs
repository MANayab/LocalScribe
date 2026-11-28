//! LLM extraction types and configuration.

use crate::meeting::{Decision, EvidenceSpan, MeetingId, Topic};
use crate::transcript::TranscriptSegment;
use chrono::{DateTime, Utc};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use thiserror::Error;
use uuid::Uuid;

/// LLM model tier configuration.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ModelTier {
    Tiny,
    Base,
    Small,
    Advanced,
}

impl Default for ModelTier {
    fn default() -> Self {
        Self::Base
    }
}

/// Extraction output from LLM with strict validation constraints.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct ExtractionOutput {
    pub meeting_id: MeetingId,
    pub decisions: Vec<Decision>,
    pub action_items: Vec<crate::meeting::ActionItem>,
    pub topics: Vec<Topic>,
    pub summary: String,
    pub key_points: Vec<String>,
    pub generated_at: DateTime<Utc>,
    pub model_used: String,
    pub processing_time_ms: u64,
}

impl ExtractionOutput {
    pub fn new(meeting_id: MeetingId, model_used: String) -> Self {
        Self {
            meeting_id,
            decisions: Vec::new(),
            action_items: Vec::new(),
            topics: Vec::new(),
            summary: String::new(),
            key_points: Vec::new(),
            generated_at: Utc::now(),
            model_used,
            processing_time_ms: 0,
        }
    }

    /// Validate all constraints on the extraction output.
    pub fn validate(&self) -> Result<(), ExtractionValidationError> {
        // Summary max 500 chars
        if self.summary.len() > 500 {
            return Err(ExtractionValidationError::SummaryTooLong {
                length: self.summary.len(),
                max: 500,
            });
        }

        // Key points max 10 items
        if self.key_points.len() > 10 {
            return Err(ExtractionValidationError::TooManyKeyPoints {
                count: self.key_points.len(),
                max: 10,
            });
        }

        // Each key point max 160 chars
        for (i, kp) in self.key_points.iter().enumerate() {
            if kp.len() > 160 {
                return Err(ExtractionValidationError::KeyPointTooLong {
                    index: i,
                    length: kp.len(),
                    max: 160,
                });
            }
        }

        // Decisions max 50
        if self.decisions.len() > 50 {
            return Err(ExtractionValidationError::TooManyDecisions {
                count: self.decisions.len(),
                max: 50,
            });
        }

        // Action items max 50
        if self.action_items.len() > 50 {
            return Err(ExtractionValidationError::TooManyActionItems {
                count: self.action_items.len(),
                max: 50,
            });
        }

        // Topics max 20
        if self.topics.len() > 20 {
            return Err(ExtractionValidationError::TooManyTopics {
                count: self.topics.len(),
                max: 20,
            });
        }

        Ok(())
    }
}

/// Validation errors for ExtractionOutput.
#[derive(Debug, Error, PartialEq, Eq, schemars::JsonSchema)]
pub enum ExtractionValidationError {
    #[error("summary length {length} exceeds maximum {max} characters")]
    SummaryTooLong { length: usize, max: usize },
    #[error("key points count {count} exceeds maximum {max}")]
    TooManyKeyPoints { count: usize, max: usize },
    #[error("key point at index {index} length {length} exceeds maximum {max} characters")]
    KeyPointTooLong {
        index: usize,
        length: usize,
        max: usize,
    },
    #[error("decisions count {count} exceeds maximum {max}")]
    TooManyDecisions { count: usize, max: usize },
    #[error("action items count {count} exceeds maximum {max}")]
    TooManyActionItems { count: usize, max: usize },
    #[error("topics count {count} exceeds maximum {max}")]
    TooManyTopics { count: usize, max: usize },
}

/// Evidence validation errors.
#[derive(Debug, Error, PartialEq, Eq, schemars::JsonSchema)]
pub enum EvidenceError {
    #[error("span {span_id} references missing segment {segment_id}")]
    MissingSegment { span_id: Uuid, segment_id: Uuid },
    #[error("span {span_id} text not found verbatim in segment {segment_id}")]
    TextMismatch { span_id: Uuid, segment_id: Uuid },
    #[error(
        "span {span_id} time range [{start_ms}, {end_ms}) outside segment [{seg_start}, {seg_end})"
    )]
    TimeRangeMismatch {
        span_id: Uuid,
        segment_id: Uuid,
        start_ms: u64,
        end_ms: u64,
        seg_start: u64,
        seg_end: u64,
    },
}

/// Validate evidence spans against transcript segments.
/// Every EvidenceSpan.text must be a verbatim substring of the corresponding TranscriptSegment.text.
pub fn validate_evidence(
    spans: &[EvidenceSpan],
    segments: &[TranscriptSegment],
) -> Result<(), EvidenceError> {
    for span in spans {
        // Find the referenced segment
        let segment = segments
            .iter()
            .find(|s| s.id == span.segment_id)
            .ok_or_else(|| EvidenceError::MissingSegment {
                span_id: span.evidence_id(),
                segment_id: span.segment_id,
            })?;

        // Check verbatim text match (case-sensitive, exact substring)
        if !segment.text.contains(&span.text) {
            return Err(EvidenceError::TextMismatch {
                span_id: span.evidence_id(),
                segment_id: span.segment_id,
            });
        }

        // Check time range is within segment bounds
        if span.start_ms < segment.start_ms || span.end_ms > segment.end_ms {
            return Err(EvidenceError::TimeRangeMismatch {
                span_id: span.evidence_id(),
                segment_id: span.segment_id,
                start_ms: span.start_ms,
                end_ms: span.end_ms,
                seg_start: segment.start_ms,
                seg_end: segment.end_ms,
            });
        }
    }
    Ok(())
}

// Need to add id() method to EvidenceSpan - will add in meeting.rs
// For now, we'll use a helper trait or the segment_id as identifier
// Actually, EvidenceSpan doesn't have its own ID in the SPEC, only segment_id
// The SPEC uses span_id in error messages - we'll use segment_id as the identifier for now
// But wait, the SPEC says span_id in errors. Let me check EvidenceSpan again.
// SPEC: pub struct EvidenceSpan { pub segment_id: Uuid, ... } - no separate id field.
// But error messages reference span_id. We'll use segment_id as the span identifier in errors.

/// Trait to get an identifier for EvidenceSpan for error reporting.
/// Since EvidenceSpan doesn't have its own ID, we use segment_id.
trait EvidenceSpanId {
    fn evidence_id(&self) -> Uuid;
}

impl EvidenceSpanId for EvidenceSpan {
    fn evidence_id(&self) -> Uuid {
        self.segment_id
    }
}
