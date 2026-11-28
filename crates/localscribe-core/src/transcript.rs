//! Transcript segment types.

use crate::meeting::SpeakerId;
use chrono::{DateTime, Utc};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// A single segment of transcribed audio.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct TranscriptSegment {
    pub id: Uuid,
    pub speaker_id: Option<SpeakerId>,
    pub start_ms: u64,
    pub end_ms: u64,
    pub text: String,
    pub confidence: f32,
    pub language: Option<String>,
    pub words: Vec<WordTimestamp>,
    pub created_at: DateTime<Utc>,
}

impl TranscriptSegment {
    pub fn new(
        speaker_id: Option<SpeakerId>,
        start_ms: u64,
        end_ms: u64,
        text: String,
        confidence: f32,
    ) -> Self {
        Self {
            id: Uuid::new_v4(),
            speaker_id,
            start_ms,
            end_ms,
            text,
            confidence,
            language: None,
            words: Vec::new(),
            created_at: Utc::now(),
        }
    }

    pub fn with_words(mut self, words: Vec<WordTimestamp>) -> Self {
        self.words = words;
        self
    }

    pub fn with_language(mut self, language: String) -> Self {
        self.language = Some(language);
        self
    }

    pub fn duration_ms(&self) -> u64 {
        self.end_ms.saturating_sub(self.start_ms)
    }
}

/// Word-level timestamp from Whisper.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct WordTimestamp {
    pub word: String,
    pub start_ms: u64,
    pub end_ms: u64,
    pub confidence: f32,
}

impl WordTimestamp {
    pub fn new(word: String, start_ms: u64, end_ms: u64, confidence: f32) -> Self {
        Self {
            word,
            start_ms,
            end_ms,
            confidence,
        }
    }
}
