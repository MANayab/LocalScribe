//! Meeting record types and core data structures.

use crate::transcript::TranscriptSegment;
use chrono::{DateTime, Utc};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use uuid::Uuid;

/// Unique identifier for a meeting record.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
pub struct MeetingId(pub Uuid);

impl MeetingId {
    pub fn new() -> Self {
        Self(Uuid::new_v4())
    }
}

impl Default for MeetingId {
    fn default() -> Self {
        Self::new()
    }
}

impl From<Uuid> for MeetingId {
    fn from(uuid: Uuid) -> Self {
        Self(uuid)
    }
}

impl From<MeetingId> for Uuid {
    fn from(id: MeetingId) -> Self {
        id.0
    }
}

impl std::fmt::Display for MeetingId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(f)
    }
}

/// Unique identifier for a speaker.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
pub struct SpeakerId(pub Uuid);

impl SpeakerId {
    pub fn new() -> Self {
        Self(Uuid::new_v4())
    }
}

impl Default for SpeakerId {
    fn default() -> Self {
        Self::new()
    }
}

impl From<Uuid> for SpeakerId {
    fn from(uuid: Uuid) -> Self {
        Self(uuid)
    }
}

impl From<SpeakerId> for Uuid {
    fn from(id: SpeakerId) -> Self {
        id.0
    }
}

impl std::fmt::Display for SpeakerId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(f)
    }
}

/// Meeting status - exact variants per SPEC.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum MeetingStatus {
    Recorded,
    Transcribed,
    Summarized,
}

impl Default for MeetingStatus {
    fn default() -> Self {
        Self::Recorded
    }
}

/// Speaker information.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Speaker {
    pub id: SpeakerId,
    pub name: Option<String>,
    pub label: String, // e.g., "Speaker 1", "John", "Unknown"
    pub is_known: bool,
}

impl Speaker {
    pub fn new(label: String) -> Self {
        Self {
            id: SpeakerId::new(),
            name: None,
            label,
            is_known: false,
        }
    }

    pub fn with_name(mut self, name: String) -> Self {
        self.name = Some(name);
        self.is_known = true;
        self
    }
}

/// Evidence span referencing a portion of the transcript.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct EvidenceSpan {
    pub segment_id: Uuid,
    pub start_ms: u64,
    pub end_ms: u64,
    pub text: String,
    pub confidence: f32,
}

impl EvidenceSpan {
    pub fn new(
        segment_id: Uuid,
        start_ms: u64,
        end_ms: u64,
        text: String,
        confidence: f32,
    ) -> Self {
        Self {
            segment_id,
            start_ms,
            end_ms,
            text,
            confidence,
        }
    }
}

/// Uncertainty level for extracted items - exact variants per SPEC.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Certainty {
    Explicit,
    Inferred,
    NeedsReview,
}

impl Default for Certainty {
    fn default() -> Self {
        Self::NeedsReview
    }
}

/// A decision made during the meeting.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Decision {
    pub id: Uuid,
    pub text: String,
    pub evidence: Vec<EvidenceSpan>,
    pub certainty: Certainty,
    pub speaker_id: Option<SpeakerId>,
    pub timestamp_ms: u64,
}

impl Decision {
    pub fn new(text: String, evidence: Vec<EvidenceSpan>, certainty: Certainty) -> Self {
        Self {
            id: Uuid::new_v4(),
            text,
            evidence,
            certainty,
            speaker_id: None,
            timestamp_ms: 0,
        }
    }

    pub fn with_speaker(mut self, speaker_id: SpeakerId) -> Self {
        self.speaker_id = Some(speaker_id);
        self
    }

    pub fn with_timestamp(mut self, timestamp_ms: u64) -> Self {
        self.timestamp_ms = timestamp_ms;
        self
    }
}

/// An action item assigned during the meeting.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct ActionItem {
    pub id: Uuid,
    pub text: String,
    pub assignee: Option<String>,
    pub due_date: Option<DateTime<Utc>>,
    pub evidence: Vec<EvidenceSpan>,
    pub certainty: Certainty,
    pub speaker_id: Option<SpeakerId>,
    pub timestamp_ms: u64,
    pub status: ActionItemStatus,
}

/// Action item status - exact variants per SPEC.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ActionItemStatus {
    Pending,
    NeedsReview,
}

impl Default for ActionItemStatus {
    fn default() -> Self {
        Self::Pending
    }
}

impl ActionItem {
    pub fn new(text: String, evidence: Vec<EvidenceSpan>, certainty: Certainty) -> Self {
        Self {
            id: Uuid::new_v4(),
            text,
            assignee: None,
            due_date: None,
            evidence,
            certainty,
            speaker_id: None,
            timestamp_ms: 0,
            status: ActionItemStatus::Pending,
        }
    }

    pub fn with_assignee(mut self, assignee: String) -> Self {
        self.assignee = Some(assignee);
        self
    }

    pub fn with_due_date(mut self, due_date: DateTime<Utc>) -> Self {
        self.due_date = Some(due_date);
        self
    }

    pub fn with_speaker(mut self, speaker_id: SpeakerId) -> Self {
        self.speaker_id = Some(speaker_id);
        self
    }

    pub fn with_timestamp(mut self, timestamp_ms: u64) -> Self {
        self.timestamp_ms = timestamp_ms;
        self
    }

    pub fn with_status(mut self, status: ActionItemStatus) -> Self {
        self.status = status;
        self
    }
}

/// A topic discussed in the meeting.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Topic {
    pub id: Uuid,
    pub name: String,
    pub summary: String,
    pub evidence: Vec<EvidenceSpan>,
    pub start_ms: u64,
    pub end_ms: u64,
    pub keywords: Vec<String>,
}

impl Topic {
    pub fn new(
        name: String,
        summary: String,
        evidence: Vec<EvidenceSpan>,
        start_ms: u64,
        end_ms: u64,
    ) -> Self {
        Self {
            id: Uuid::new_v4(),
            name,
            summary,
            evidence,
            start_ms,
            end_ms,
            keywords: Vec::new(),
        }
    }

    pub fn with_keywords(mut self, keywords: Vec<String>) -> Self {
        self.keywords = keywords;
        self
    }
}

/// Complete meeting record with all extracted information.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct MeetingRecord {
    pub id: MeetingId,
    pub title: String,
    pub status: MeetingStatus,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub started_at: Option<DateTime<Utc>>,
    pub ended_at: Option<DateTime<Utc>>,
    pub duration_ms: u64,
    pub speakers: Vec<Speaker>,
    pub segments: Vec<TranscriptSegment>,
    pub decisions: Vec<Decision>,
    pub action_items: Vec<ActionItem>,
    pub topics: Vec<Topic>,
    pub summary: Option<String>,
    pub metadata: HashMap<String, String>,
}

impl MeetingRecord {
    pub fn new(title: String) -> Self {
        let now = Utc::now();
        Self {
            id: MeetingId::new(),
            title,
            status: MeetingStatus::Recorded,
            created_at: now,
            updated_at: now,
            started_at: None,
            ended_at: None,
            duration_ms: 0,
            speakers: Vec::new(),
            segments: Vec::new(),
            decisions: Vec::new(),
            action_items: Vec::new(),
            topics: Vec::new(),
            summary: None,
            metadata: HashMap::new(),
        }
    }

    pub fn with_id(mut self, id: MeetingId) -> Self {
        self.id = id;
        self
    }

    pub fn add_segment(&mut self, segment: TranscriptSegment) {
        self.segments.push(segment);
        self.updated_at = Utc::now();
    }

    pub fn add_decision(&mut self, decision: Decision) {
        self.decisions.push(decision);
        self.updated_at = Utc::now();
    }

    pub fn add_action_item(&mut self, action_item: ActionItem) {
        self.action_items.push(action_item);
        self.updated_at = Utc::now();
    }

    pub fn add_topic(&mut self, topic: Topic) {
        self.topics.push(topic);
        self.updated_at = Utc::now();
    }

    pub fn add_speaker(&mut self, speaker: Speaker) {
        self.speakers.push(speaker);
        self.updated_at = Utc::now();
    }

    pub fn get_speaker(&self, id: SpeakerId) -> Option<&Speaker> {
        self.speakers.iter().find(|s| s.id == id)
    }

    pub fn get_speaker_mut(&mut self, id: SpeakerId) -> Option<&mut Speaker> {
        self.speakers.iter_mut().find(|s| s.id == id)
    }

    pub fn set_status(&mut self, status: MeetingStatus) {
        self.status = status;
        self.updated_at = Utc::now();
    }

    pub fn set_started(&mut self, started_at: DateTime<Utc>) {
        self.started_at = Some(started_at);
        self.updated_at = Utc::now();
    }

    pub fn set_ended(&mut self, ended_at: DateTime<Utc>) {
        self.ended_at = Some(ended_at);
        if let Some(started) = self.started_at {
            self.duration_ms = (ended_at - started).num_milliseconds() as u64;
        }
        self.updated_at = Utc::now();
    }

    pub fn set_summary(&mut self, summary: String) {
        self.summary = Some(summary);
        self.updated_at = Utc::now();
    }
}
