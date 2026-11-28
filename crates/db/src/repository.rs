//! MeetingRepository implementation for complete meeting graph persistence.

use crate::pool::Pool;
use anyhow::{Context, Result};
use chrono::{DateTime, Utc};
use localscribe_core::{
    ActionItem, ActionItemStatus, Certainty, Decision, EvidenceSpan, MeetingId, MeetingRecord,
    MeetingStatus, Speaker, SpeakerId, Topic, TranscriptSegment,
};
use rusqlite::{params, OptionalExtension, Transaction};
use serde_json;
use std::collections::HashMap;
use uuid::Uuid;

/// Repository for meeting persistence operations.
pub struct MeetingRepository {
    pool: Pool,
}

impl MeetingRepository {
    /// Create a new MeetingRepository with the given pool.
    pub fn new(pool: Pool) -> Self {
        Self { pool }
    }

    // ========================================================================
    // UUID Conversion Helpers
    // ========================================================================

    /// Convert UUID to TEXT for storage.
    fn uuid_to_text(uuid: &Uuid) -> String {
        uuid.to_string()
    }

    /// Convert MeetingId to TEXT for storage.
    fn meeting_id_to_text(id: &MeetingId) -> String {
        id.0.to_string()
    }

    /// Convert SpeakerId to TEXT for storage.
    fn speaker_id_to_text(id: &SpeakerId) -> String {
        id.0.to_string()
    }

    /// Convert TEXT to UUID from storage.
    fn text_to_uuid(text: &str) -> Result<Uuid> {
        Uuid::parse_str(text).context("Invalid UUID format")
    }

    /// Convert Option<Uuid> to Option<String> for storage.
    fn opt_uuid_to_text(uuid: &Option<Uuid>) -> Option<String> {
        uuid.as_ref().map(Self::uuid_to_text)
    }

    /// Convert Option<MeetingId> to Option<String> for storage.
    fn opt_meeting_id_to_text(id: &Option<MeetingId>) -> Option<String> {
        id.as_ref().map(Self::meeting_id_to_text)
    }

    /// Convert Option<SpeakerId> to Option<String> for storage.
    fn opt_speaker_id_to_text(id: &Option<SpeakerId>) -> Option<String> {
        id.as_ref().map(Self::speaker_id_to_text)
    }

    /// Convert Option<String> to Option<Uuid> from storage.
    fn opt_text_to_uuid(text: &Option<String>) -> Result<Option<Uuid>> {
        text.as_ref().map(|s| Self::text_to_uuid(s)).transpose()
    }

    /// Convert Option<String> to Option<MeetingId> from storage.
    fn opt_text_to_meeting_id(text: &Option<String>) -> Result<Option<MeetingId>> {
        text.as_ref()
            .map(|s| Self::text_to_uuid(s).map(MeetingId))
            .transpose()
    }

    /// Convert Option<String> to Option<SpeakerId> from storage.
    fn opt_text_to_speaker_id(text: &Option<String>) -> Result<Option<SpeakerId>> {
        text.as_ref()
            .map(|s| Self::text_to_uuid(s).map(SpeakerId))
            .transpose()
    }

    // ========================================================================
    // Enum Mapping Helpers (Serde snake_case <-> DB PascalCase)
    // ========================================================================

    /// Convert MeetingStatus to DB string (PascalCase).
    fn meeting_status_to_db(status: &MeetingStatus) -> &'static str {
        match status {
            MeetingStatus::Recorded => "Recorded",
            MeetingStatus::Transcribed => "Transcribed",
            MeetingStatus::Summarized => "Summarized",
        }
    }

    /// Convert DB string (PascalCase) to MeetingStatus.
    fn db_to_meeting_status(s: &str) -> Result<MeetingStatus> {
        match s {
            "Recorded" => Ok(MeetingStatus::Recorded),
            "Transcribed" => Ok(MeetingStatus::Transcribed),
            "Summarized" => Ok(MeetingStatus::Summarized),
            other => anyhow::bail!("Invalid MeetingStatus: {}", other),
        }
    }

    /// Convert Certainty to DB string (PascalCase).
    fn certainty_to_db(certainty: &Certainty) -> &'static str {
        match certainty {
            Certainty::Explicit => "Explicit",
            Certainty::Inferred => "Inferred",
            Certainty::NeedsReview => "NeedsReview",
        }
    }

    /// Convert DB string (PascalCase) to Certainty.
    fn db_to_certainty(s: &str) -> Result<Certainty> {
        match s {
            "Explicit" => Ok(Certainty::Explicit),
            "Inferred" => Ok(Certainty::Inferred),
            "NeedsReview" => Ok(Certainty::NeedsReview),
            other => anyhow::bail!("Invalid Certainty: {}", other),
        }
    }

    /// Convert ActionItemStatus to DB string (PascalCase).
    fn action_item_status_to_db(status: &ActionItemStatus) -> &'static str {
        match status {
            ActionItemStatus::Pending => "Pending",
            ActionItemStatus::NeedsReview => "NeedsReview",
        }
    }

    /// Convert DB string (PascalCase) to ActionItemStatus.
    fn db_to_action_item_status(s: &str) -> Result<ActionItemStatus> {
        match s {
            "Pending" => Ok(ActionItemStatus::Pending),
            "NeedsReview" => Ok(ActionItemStatus::NeedsReview),
            other => anyhow::bail!("Invalid ActionItemStatus: {}", other),
        }
    }

    // ========================================================================
    // JSON Serialization Helpers
    // ========================================================================

    /// Serialize a value to JSON string for storage.
    fn to_json<T: serde::Serialize>(value: &T) -> Result<String> {
        serde_json::to_string(value).context("Failed to serialize to JSON")
    }

    /// Deserialize a JSON string from storage.
    fn from_json<T: serde::de::DeserializeOwned>(json: &str) -> Result<T> {
        serde_json::from_str(json).context("Failed to deserialize from JSON")
    }

    /// Serialize Option<T> to JSON string (NULL if None).
    fn opt_to_json<T: serde::Serialize>(value: &Option<T>) -> Result<Option<String>> {
        value.as_ref().map(Self::to_json).transpose()
    }

    /// Deserialize Option<String> to Option<T> (None if NULL).
    fn opt_from_json<T: serde::de::DeserializeOwned>(json: &Option<String>) -> Result<Option<T>> {
        json.as_ref().map(|s| Self::from_json(s)).transpose()
    }

    // ========================================================================
    // Numeric Safety Helpers
    // ========================================================================

    /// Convert i64 to u32 with validation (non-negative).
    fn i64_to_u32(val: i64, field: &str) -> Result<u32> {
        if val < 0 {
            anyhow::bail!("Negative value for {}: {}", field, val);
        }
        u32::try_from(val).context(format!("Value too large for {}: {}", field, val))
    }

    /// Convert i64 to f32 with validation (0.0 to 1.0).
    fn i64_to_f32_confidence(val: i64, field: &str) -> Result<f32> {
        let f = val as f32;
        if !(0.0..=1.0).contains(&f) {
            anyhow::bail!("Confidence out of range [0,1] for {}: {}", field, f);
        }
        Ok(f)
    }

    /// Convert i64 to f32 (general).
    fn i64_to_f32(val: i64) -> f32 {
        val as f32
    }

    // ========================================================================
    // Date/Time Handling Helpers
    // ========================================================================

    /// Convert DateTime<Utc> to RFC3339 string for storage.
    fn datetime_to_text(dt: &DateTime<Utc>) -> String {
        dt.to_rfc3339()
    }

    /// Convert RFC3339 string to DateTime<Utc>.
    fn text_to_datetime(text: &str) -> Result<DateTime<Utc>> {
        DateTime::parse_from_rfc3339(text)
            .context("Invalid RFC3339 datetime")
            .map(|dt| dt.with_timezone(&Utc))
    }

    /// Convert Option<DateTime<Utc>> to Option<String>.
    fn opt_datetime_to_text(dt: &Option<DateTime<Utc>>) -> Option<String> {
        dt.as_ref().map(Self::datetime_to_text)
    }

    /// Convert Option<String> to Option<DateTime<Utc>>.
    fn opt_text_to_datetime(text: &Option<String>) -> Result<Option<DateTime<Utc>>> {
        text.as_ref().map(|s| Self::text_to_datetime(s)).transpose()
    }

    // ========================================================================
    // Validation Helpers
    // ========================================================================

    /// Validate evidence spans against transcript segments.
    fn validate_evidence(spans: &[EvidenceSpan], segments: &[TranscriptSegment]) -> Result<()> {
        // Build segment lookup by ID
        let segment_map: HashMap<Uuid, &TranscriptSegment> =
            segments.iter().map(|s| (s.id, s)).collect();

        for span in spans {
            // Check segment exists
            let segment = segment_map
                .get(&span.segment_id)
                .ok_or_else(|| anyhow::anyhow!("Missing segment for span: {}", span.segment_id))?;

            // Check time range within segment
            if span.start_ms < segment.start_ms || span.end_ms > segment.end_ms {
                anyhow::bail!(
                    "Time range mismatch: span [{}, {}] outside segment [{}, {}]",
                    span.start_ms,
                    span.end_ms,
                    segment.start_ms,
                    segment.end_ms
                );
            }

            // Verify verbatim text match (case-sensitive, exact substring)
            if !segment.text.contains(&span.text) {
                anyhow::bail!(
                    "Text mismatch: span text '{}' not found verbatim in segment",
                    span.text
                );
            }
        }
        Ok(())
    }

    // ========================================================================
    // Core CRUD Operations
    // ========================================================================

    /// Create a new meeting record.
    pub fn create(&self, meeting: &MeetingRecord) -> Result<()> {
        let conn = self.pool.get()?;

        conn.execute(
            r#"
            INSERT INTO meetings (
                id, title, started_at, ended_at, status,
                metadata_json,
                created_at, updated_at
            ) VALUES (?, ?, ?, ?, ?, ?, ?, ?)
            "#,
            params![
                Self::meeting_id_to_text(&meeting.id),
                meeting.title,
                Self::opt_datetime_to_text(&meeting.started_at),
                Self::opt_datetime_to_text(&meeting.ended_at),
                Self::meeting_status_to_db(&meeting.status),
                Self::to_json(&meeting.metadata)?,
                Self::datetime_to_text(&meeting.created_at),
                Self::datetime_to_text(&meeting.updated_at),
            ],
        )?;
        Ok(())
    }

    /// Get a meeting by ID.
    pub fn get(&self, id: &MeetingId) -> Result<Option<MeetingRecord>> {
        let conn = self.pool.get()?;
        let id_str = Self::meeting_id_to_text(id);

        let meeting = conn
            .query_row(
                r#"
                SELECT id, title, started_at, ended_at, status,
                       metadata_json,
                       created_at, updated_at
                FROM meetings WHERE id = ?
                "#,
                params![id_str],
                |row| self.row_to_meeting(row),
            )
            .optional()?;

        Ok(meeting)
    }

    /// Update an existing meeting.
    pub fn update(&self, meeting: &MeetingRecord) -> Result<()> {
        let conn = self.pool.get()?;

        let updated = conn.execute(
            r#"
            UPDATE meetings SET
                title = ?, started_at = ?, ended_at = ?, status = ?,
                metadata_json = ?,
                updated_at = ?
            WHERE id = ?
            "#,
            params![
                meeting.title,
                Self::opt_datetime_to_text(&meeting.started_at),
                Self::opt_datetime_to_text(&meeting.ended_at),
                Self::meeting_status_to_db(&meeting.status),
                Self::to_json(&meeting.metadata)?,
                Self::datetime_to_text(&meeting.updated_at),
                Self::meeting_id_to_text(&meeting.id),
            ],
        )?;
        if updated == 0 {
            anyhow::bail!("Meeting not found for update: {}", meeting.id);
        }
        Ok(())
    }

    /// Delete a meeting by ID (cascades to child tables via FK).
    pub fn delete(&self, id: &MeetingId) -> Result<()> {
        let conn = self.pool.get()?;
        let id_str = Self::meeting_id_to_text(id);
        let deleted = conn.execute("DELETE FROM meetings WHERE id = ?", params![id_str])?;
        if deleted == 0 {
            anyhow::bail!("Meeting not found for deletion: {}", id);
        }
        Ok(())
    }

    /// List all meetings, ordered by started_at DESC (nullable, so NULLs last).
    pub fn list(&self) -> Result<Vec<MeetingRecord>> {
        let conn = self.pool.get()?;
        let mut stmt = conn.prepare(
            r#"
            SELECT id, title, started_at, ended_at, status,
                   metadata_json,
                   created_at, updated_at
            FROM meetings ORDER BY started_at DESC NULLS LAST
            "#,
        )?;
        let rows = stmt.query_map([], |row| self.row_to_meeting(row))?;
        let mut meetings = Vec::new();
        for row in rows {
            meetings.push(row?);
        }
        Ok(meetings)
    }

    // ========================================================================
    // Row Mapping
    // ========================================================================

    fn row_to_meeting(&self, row: &rusqlite::Row) -> Result<MeetingRecord, rusqlite::Error> {
        let id_str: String = row.get(0)?;
        let started_at_str: Option<String> = row.get(2)?;
        let ended_at_str: Option<String> = row.get(3)?;
        let metadata_json: Option<String> = row.get(5)?;

        let metadata: HashMap<String, String> = Self::from_json(&metadata_json.unwrap_or_default())
            .map_err(|e| {
                rusqlite::Error::FromSqlConversionFailure(
                    0,
                    rusqlite::types::Type::Text,
                    Box::new(std::io::Error::other(e.to_string())),
                )
            })?;

        Ok(MeetingRecord {
            id: MeetingId(Self::text_to_uuid(&id_str).map_err(|e| {
                rusqlite::Error::FromSqlConversionFailure(
                    0,
                    rusqlite::types::Type::Text,
                    Box::new(std::io::Error::other(e.to_string())),
                )
            })?),
            title: row.get(1)?,
            started_at: Self::opt_text_to_datetime(&started_at_str).map_err(|e| {
                rusqlite::Error::FromSqlConversionFailure(
                    0,
                    rusqlite::types::Type::Text,
                    Box::new(std::io::Error::other(e.to_string())),
                )
            })?,
            ended_at: Self::opt_text_to_datetime(&ended_at_str).map_err(|e| {
                rusqlite::Error::FromSqlConversionFailure(
                    0,
                    rusqlite::types::Type::Text,
                    Box::new(std::io::Error::other(e.to_string())),
                )
            })?,
            status: Self::db_to_meeting_status(&row.get::<_, String>(4)?).map_err(|e| {
                rusqlite::Error::FromSqlConversionFailure(
                    0,
                    rusqlite::types::Type::Text,
                    Box::new(std::io::Error::other(e.to_string())),
                )
            })?,
            metadata,
            created_at: Self::text_to_datetime(&row.get::<_, String>(6)?).map_err(|e| {
                rusqlite::Error::FromSqlConversionFailure(
                    0,
                    rusqlite::types::Type::Text,
                    Box::new(std::io::Error::other(e.to_string())),
                )
            })?,
            updated_at: Self::text_to_datetime(&row.get::<_, String>(7)?).map_err(|e| {
                rusqlite::Error::FromSqlConversionFailure(
                    0,
                    rusqlite::types::Type::Text,
                    Box::new(std::io::Error::other(e.to_string())),
                )
            })?,
            // Default/empty for fields loaded via load_complete_meeting
            speakers: Vec::new(),
            segments: Vec::new(),
            decisions: Vec::new(),
            action_items: Vec::new(),
            topics: Vec::new(),
            summary: None,
            duration_ms: 0,
        })
    }

    // ========================================================================
    // Complete Meeting Graph Persistence
    // ========================================================================

    /// Save a complete meeting with all related entities in a single atomic transaction.
    /// Uses child graph replacement semantics: deletes existing children and re-inserts.
    pub fn save_complete_meeting(&self, meeting: &MeetingRecord) -> Result<()> {
        let mut conn = self.pool.get()?;
        let tx = conn.transaction()?;

        // 1. Upsert meeting
        self.upsert_meeting_tx(&tx, meeting)?;

        // 2. Replace speakers
        self.replace_speakers_tx(&tx, &meeting.id, &meeting.speakers)?;

        // 3. Replace transcript segments
        self.replace_segments_tx(&tx, &meeting.id, &meeting.segments)?;

        // 4. Validate all evidence before persisting decisions/action_items/topics
        self.validate_all_evidence(meeting)?;

        // 5. Replace decisions
        self.replace_decisions_tx(&tx, &meeting.id, &meeting.decisions)?;

        // 6. Replace action items
        self.replace_action_items_tx(&tx, &meeting.id, &meeting.action_items)?;

        // 7. Replace topics
        self.replace_topics_tx(&tx, &meeting.id, &meeting.topics)?;

        tx.commit()?;
        Ok(())
    }

    /// Load a complete meeting with all related entities.
    pub fn load_complete_meeting(&self, id: &MeetingId) -> Result<Option<MeetingRecord>> {
        let conn = self.pool.get()?;
        let id_str = Self::meeting_id_to_text(id);

        // Load meeting
        let mut meeting = match self.get(id)? {
            Some(m) => m,
            None => return Ok(None),
        };

        // Load speakers
        meeting.speakers = self.load_speakers(&conn, &id_str)?;

        // Load transcript segments
        meeting.segments = self.load_segments(&conn, &id_str)?;

        // Load decisions
        meeting.decisions = self.load_decisions(&conn, &id_str)?;

        // Load action items
        meeting.action_items = self.load_action_items(&conn, &id_str)?;

        // Load topics
        meeting.topics = self.load_topics(&conn, &id_str)?;

        Ok(Some(meeting))
    }

    // ========================================================================
    // Transaction Helpers for Graph Persistence
    // ========================================================================

    fn upsert_meeting_tx(&self, tx: &Transaction, meeting: &MeetingRecord) -> Result<()> {
        // Try insert first
        let inserted = tx.execute(
            r#"
            INSERT INTO meetings (
                id, title, started_at, ended_at, status,
                metadata_json,
                created_at, updated_at
            ) VALUES (?, ?, ?, ?, ?, ?, ?, ?)
            "#,
            params![
                Self::meeting_id_to_text(&meeting.id),
                meeting.title,
                Self::opt_datetime_to_text(&meeting.started_at),
                Self::opt_datetime_to_text(&meeting.ended_at),
                Self::meeting_status_to_db(&meeting.status),
                Self::to_json(&meeting.metadata)?,
                Self::datetime_to_text(&meeting.created_at),
                Self::datetime_to_text(&meeting.updated_at),
            ],
        );

        if inserted.is_err() {
            // Update if exists
            tx.execute(
                r#"
                UPDATE meetings SET
                    title = ?, started_at = ?, ended_at = ?, status = ?,
                    metadata_json = ?,
                    updated_at = ?
                WHERE id = ?
                "#,
                params![
                    meeting.title,
                    Self::opt_datetime_to_text(&meeting.started_at),
                    Self::opt_datetime_to_text(&meeting.ended_at),
                    Self::meeting_status_to_db(&meeting.status),
                    Self::to_json(&meeting.metadata)?,
                    Self::datetime_to_text(&meeting.updated_at),
                    Self::meeting_id_to_text(&meeting.id),
                ],
            )?;
        }
        Ok(())
    }

    fn replace_speakers_tx(
        &self,
        tx: &Transaction,
        meeting_id: &MeetingId,
        speakers: &[Speaker],
    ) -> Result<()> {
        let meeting_id_str = Self::meeting_id_to_text(meeting_id);

        // Delete existing speakers
        tx.execute(
            "DELETE FROM speakers WHERE meeting_id = ?",
            params![meeting_id_str],
        )?;

        // Insert new speakers
        for speaker in speakers {
            tx.execute(
                r#"
                INSERT INTO speakers (id, meeting_id, name, label, is_known, created_at)
                VALUES (?, ?, ?, ?, ?, ?)
                "#,
                params![
                    Self::speaker_id_to_text(&speaker.id),
                    meeting_id_str,
                    speaker.name,
                    speaker.label,
                    speaker.is_known,
                    chrono::Utc::now().to_rfc3339(),
                ],
            )?;
        }
        Ok(())
    }

    fn replace_segments_tx(
        &self,
        tx: &Transaction,
        meeting_id: &MeetingId,
        segments: &[TranscriptSegment],
    ) -> Result<()> {
        let meeting_id_str = Self::meeting_id_to_text(meeting_id);

        // Delete existing segments (cascades to words via FK)
        tx.execute(
            "DELETE FROM segments WHERE meeting_id = ?",
            params![meeting_id_str],
        )?;

        // Insert new segments and their words
        for segment in segments {
            tx.execute(
                r#"
                INSERT INTO segments (
                    id, meeting_id, speaker_id, start_ms, end_ms, text, confidence, language, words_json, created_at
                ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
                "#,
                params![
                    Self::uuid_to_text(&segment.id),
                    meeting_id_str,
                    Self::opt_speaker_id_to_text(&segment.speaker_id),
                    segment.start_ms as i64,
                    segment.end_ms as i64,
                    segment.text,
                    segment.confidence,
                    segment.language,
                    Self::to_json(&segment.words)?,
                    chrono::Utc::now().to_rfc3339(),
                ],
            )?;
        }
        Ok(())
    }

    fn validate_all_evidence(&self, meeting: &MeetingRecord) -> Result<()> {
        // Collect all evidence spans from decisions, action_items, topics
        let mut all_spans = Vec::new();
        for decision in &meeting.decisions {
            all_spans.extend(decision.evidence.iter().cloned());
        }
        for action_item in &meeting.action_items {
            all_spans.extend(action_item.evidence.iter().cloned());
        }
        for topic in &meeting.topics {
            all_spans.extend(topic.evidence.iter().cloned());
        }

        if all_spans.is_empty() {
            return Ok(());
        }

        // Validate against transcript segments
        Self::validate_evidence(&all_spans, &meeting.segments)
    }

    fn replace_decisions_tx(
        &self,
        tx: &Transaction,
        meeting_id: &MeetingId,
        decisions: &[Decision],
    ) -> Result<()> {
        let meeting_id_str = Self::meeting_id_to_text(meeting_id);

        // Delete existing decisions
        tx.execute(
            "DELETE FROM decisions WHERE meeting_id = ?",
            params![meeting_id_str],
        )?;

        // Insert new decisions
        for decision in decisions {
            tx.execute(
                r#"
                INSERT INTO decisions (id, meeting_id, text, evidence_json, certainty, speaker_id, timestamp_ms, created_at)
                VALUES (?, ?, ?, ?, ?, ?, ?, ?)
                "#,
                params![
                    Self::uuid_to_text(&decision.id),
                    meeting_id_str,
                    decision.text,
                    Self::to_json(&decision.evidence)?,
                    Self::certainty_to_db(&decision.certainty),
                    Self::opt_speaker_id_to_text(&decision.speaker_id),
                    decision.timestamp_ms as i64,
                    chrono::Utc::now().to_rfc3339(),
                ],
            )?;
        }
        Ok(())
    }

    fn replace_action_items_tx(
        &self,
        tx: &Transaction,
        meeting_id: &MeetingId,
        action_items: &[ActionItem],
    ) -> Result<()> {
        let meeting_id_str = Self::meeting_id_to_text(meeting_id);

        // Delete existing action items
        tx.execute(
            "DELETE FROM action_items WHERE meeting_id = ?",
            params![meeting_id_str],
        )?;

        // Insert new action items
        for item in action_items {
            tx.execute(
                r#"
                INSERT INTO action_items (id, meeting_id, text, evidence_json, certainty, speaker_id, timestamp_ms, status, assignee, due_date, created_at)
                VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
                "#,
                params![
                    Self::uuid_to_text(&item.id),
                    meeting_id_str,
                    item.text,
                    Self::to_json(&item.evidence)?,
                    Self::certainty_to_db(&item.certainty),
                    Self::opt_speaker_id_to_text(&item.speaker_id),
                    item.timestamp_ms as i64,
                    Self::action_item_status_to_db(&item.status),
                    item.assignee,
                    Self::opt_datetime_to_text(&item.due_date),
                    chrono::Utc::now().to_rfc3339(),
                ],
            )?;
        }
        Ok(())
    }

    fn replace_topics_tx(
        &self,
        tx: &Transaction,
        meeting_id: &MeetingId,
        topics: &[Topic],
    ) -> Result<()> {
        let meeting_id_str = Self::meeting_id_to_text(meeting_id);

        // Delete existing topics
        tx.execute(
            "DELETE FROM topics WHERE meeting_id = ?",
            params![meeting_id_str],
        )?;

        // Insert new topics
        for topic in topics {
            tx.execute(
                r#"
                INSERT INTO topics (id, meeting_id, name, summary, evidence_json, start_ms, end_ms, keywords_json, created_at)
                VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)
                "#,
                params![
                    Self::uuid_to_text(&topic.id),
                    meeting_id_str,
                    topic.name,
                    topic.summary,
                    Self::to_json(&topic.evidence)?,
                    topic.start_ms as i64,
                    topic.end_ms as i64,
                    Self::to_json(&topic.keywords)?,
                    chrono::Utc::now().to_rfc3339(),
                ],
            )?;
        }
        Ok(())
    }

    // ========================================================================
    // Loading Helpers for Complete Meeting
    // ========================================================================

    fn load_speakers(&self, conn: &rusqlite::Connection, meeting_id: &str) -> Result<Vec<Speaker>> {
        let mut stmt = conn.prepare(
            r#"
            SELECT id, meeting_id, name, label, is_known, created_at
            FROM speakers WHERE meeting_id = ?
            ORDER BY created_at
            "#,
        )?;
        let rows = stmt.query_map(
            params![meeting_id],
            |row| -> Result<Speaker, rusqlite::Error> {
                let id_str: String = row.get(0)?;

                Ok(Speaker {
                    id: SpeakerId(Self::text_to_uuid(&id_str).map_err(|e| {
                        rusqlite::Error::FromSqlConversionFailure(
                            0,
                            rusqlite::types::Type::Text,
                            Box::new(std::io::Error::other(e.to_string())),
                        )
                    })?),
                    name: row.get(2)?,
                    label: row.get(3)?,
                    is_known: row.get(4)?,
                })
            },
        )?;

        let mut speakers = Vec::new();
        for row in rows {
            speakers.push(row?);
        }
        Ok(speakers)
    }

    fn load_segments(
        &self,
        conn: &rusqlite::Connection,
        meeting_id: &str,
    ) -> Result<Vec<TranscriptSegment>> {
        let mut stmt = conn.prepare(
            r#"
            SELECT id, meeting_id, speaker_id, start_ms, end_ms, text, confidence, language, words_json, created_at
            FROM segments WHERE meeting_id = ?
            ORDER BY start_ms
            "#,
        )?;
        let rows = stmt.query_map(
            params![meeting_id],
            |row| -> Result<TranscriptSegment, rusqlite::Error> {
                let id_str: String = row.get(0)?;
                let speaker_id_str: Option<String> = row.get(2)?;
                let words_json: String = row.get(8)?;

                Ok(TranscriptSegment {
                    id: Self::text_to_uuid(&id_str).map_err(|e| {
                        rusqlite::Error::FromSqlConversionFailure(
                            0,
                            rusqlite::types::Type::Text,
                            Box::new(std::io::Error::other(e.to_string())),
                        )
                    })?,
                    speaker_id: Self::opt_text_to_speaker_id(&speaker_id_str).map_err(|e| {
                        rusqlite::Error::FromSqlConversionFailure(
                            0,
                            rusqlite::types::Type::Text,
                            Box::new(std::io::Error::other(e.to_string())),
                        )
                    })?,
                    start_ms: row.get::<_, i64>(3)? as u64,
                    end_ms: row.get::<_, i64>(4)? as u64,
                    text: row.get(5)?,
                    confidence: row.get(6)?,
                    language: row.get(7)?,
                    words: Self::from_json(&words_json).unwrap_or_default(),
                    created_at: Self::text_to_datetime(&row.get::<_, String>(9)?).map_err(|e| {
                        rusqlite::Error::FromSqlConversionFailure(
                            0,
                            rusqlite::types::Type::Text,
                            Box::new(std::io::Error::other(e.to_string())),
                        )
                    })?,
                })
            },
        )?;

        let mut segments = Vec::new();
        for row in rows {
            segments.push(row?);
        }
        Ok(segments)
    }

    fn load_decisions(
        &self,
        conn: &rusqlite::Connection,
        meeting_id: &str,
    ) -> Result<Vec<Decision>> {
        let mut stmt = conn.prepare(
            r#"
            SELECT id, meeting_id, text, evidence_json, certainty, speaker_id, timestamp_ms, created_at
            FROM decisions WHERE meeting_id = ?
            ORDER BY created_at
            "#,
        )?;
        let rows = stmt.query_map(
            params![meeting_id],
            |row| -> Result<Decision, rusqlite::Error> {
                let id_str: String = row.get(0)?;
                let evidence_json: String = row.get(3)?;
                let speaker_id_str: Option<String> = row.get(5)?;

                Ok(Decision {
                    id: Self::text_to_uuid(&id_str).map_err(|e| {
                        rusqlite::Error::FromSqlConversionFailure(
                            0,
                            rusqlite::types::Type::Text,
                            Box::new(std::io::Error::other(e.to_string())),
                        )
                    })?,
                    text: row.get(2)?,
                    evidence: Self::from_json(&evidence_json).map_err(|e| {
                        rusqlite::Error::FromSqlConversionFailure(
                            0,
                            rusqlite::types::Type::Text,
                            Box::new(std::io::Error::other(e.to_string())),
                        )
                    })?,
                    certainty: Self::db_to_certainty(&row.get::<_, String>(4)?).map_err(|e| {
                        rusqlite::Error::FromSqlConversionFailure(
                            0,
                            rusqlite::types::Type::Text,
                            Box::new(std::io::Error::other(e.to_string())),
                        )
                    })?,
                    speaker_id: Self::opt_text_to_speaker_id(&speaker_id_str).map_err(|e| {
                        rusqlite::Error::FromSqlConversionFailure(
                            0,
                            rusqlite::types::Type::Text,
                            Box::new(std::io::Error::other(e.to_string())),
                        )
                    })?,
                    timestamp_ms: row.get::<_, i64>(6)? as u64,
                })
            },
        )?;

        let mut decisions = Vec::new();
        for row in rows {
            decisions.push(row?);
        }
        Ok(decisions)
    }

    fn load_action_items(
        &self,
        conn: &rusqlite::Connection,
        meeting_id: &str,
    ) -> Result<Vec<ActionItem>> {
        let mut stmt = conn.prepare(
            r#"
            SELECT id, meeting_id, text, evidence_json, certainty, speaker_id, timestamp_ms, status, assignee, due_date, created_at
            FROM action_items WHERE meeting_id = ?
            ORDER BY created_at
            "#,
        )?;
        let rows = stmt.query_map(
            params![meeting_id],
            |row| -> Result<ActionItem, rusqlite::Error> {
                let id_str: String = row.get(0)?;
                let evidence_json: String = row.get(3)?;
                let speaker_id_str: Option<String> = row.get(5)?;
                let due_date_str: Option<String> = row.get(9)?;

                Ok(ActionItem {
                    id: Self::text_to_uuid(&id_str).map_err(|e| {
                        rusqlite::Error::FromSqlConversionFailure(
                            0,
                            rusqlite::types::Type::Text,
                            Box::new(std::io::Error::other(e.to_string())),
                        )
                    })?,
                    text: row.get(2)?,
                    evidence: Self::from_json(&evidence_json).map_err(|e| {
                        rusqlite::Error::FromSqlConversionFailure(
                            0,
                            rusqlite::types::Type::Text,
                            Box::new(std::io::Error::other(e.to_string())),
                        )
                    })?,
                    certainty: Self::db_to_certainty(&row.get::<_, String>(4)?).map_err(|e| {
                        rusqlite::Error::FromSqlConversionFailure(
                            0,
                            rusqlite::types::Type::Text,
                            Box::new(std::io::Error::other(e.to_string())),
                        )
                    })?,
                    speaker_id: Self::opt_text_to_speaker_id(&speaker_id_str).map_err(|e| {
                        rusqlite::Error::FromSqlConversionFailure(
                            0,
                            rusqlite::types::Type::Text,
                            Box::new(std::io::Error::other(e.to_string())),
                        )
                    })?,
                    timestamp_ms: row.get::<_, i64>(6)? as u64,
                    status: Self::db_to_action_item_status(&row.get::<_, String>(7)?).map_err(
                        |e| {
                            rusqlite::Error::FromSqlConversionFailure(
                                0,
                                rusqlite::types::Type::Text,
                                Box::new(std::io::Error::other(e.to_string())),
                            )
                        },
                    )?,
                    assignee: row.get(8)?,
                    due_date: Self::opt_text_to_datetime(&due_date_str).map_err(|e| {
                        rusqlite::Error::FromSqlConversionFailure(
                            0,
                            rusqlite::types::Type::Text,
                            Box::new(std::io::Error::other(e.to_string())),
                        )
                    })?,
                })
            },
        )?;

        let mut items = Vec::new();
        for row in rows {
            items.push(row?);
        }
        Ok(items)
    }

    fn load_topics(&self, conn: &rusqlite::Connection, meeting_id: &str) -> Result<Vec<Topic>> {
        let mut stmt = conn.prepare(
            r#"
            SELECT id, meeting_id, name, summary, evidence_json, start_ms, end_ms, keywords_json, created_at
            FROM topics WHERE meeting_id = ?
            ORDER BY start_ms
            "#,
        )?;
        let rows = stmt.query_map(
            params![meeting_id],
            |row| -> Result<Topic, rusqlite::Error> {
                let id_str: String = row.get(0)?;
                let evidence_json: String = row.get(4)?;
                let keywords_json: String = row.get(7)?;

                Ok(Topic {
                    id: Self::text_to_uuid(&id_str).map_err(|e| {
                        rusqlite::Error::FromSqlConversionFailure(
                            0,
                            rusqlite::types::Type::Text,
                            Box::new(std::io::Error::other(e.to_string())),
                        )
                    })?,
                    name: row.get(2)?,
                    summary: row.get(3)?,
                    evidence: Self::from_json(&evidence_json).map_err(|e| {
                        rusqlite::Error::FromSqlConversionFailure(
                            0,
                            rusqlite::types::Type::Text,
                            Box::new(std::io::Error::other(e.to_string())),
                        )
                    })?,
                    start_ms: row.get::<_, i64>(5)? as u64,
                    end_ms: row.get::<_, i64>(6)? as u64,
                    keywords: Self::from_json(&keywords_json).unwrap_or_default(),
                })
            },
        )?;

        let mut topics = Vec::new();
        for row in rows {
            topics.push(row?);
        }
        Ok(topics)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pool::Pool;
    use chrono::Utc;
    use localscribe_core::{
        ActionItem, ActionItemStatus, Certainty, Decision, EvidenceSpan, MeetingId, MeetingRecord,
        MeetingStatus, Speaker, SpeakerId, Topic, TranscriptSegment, WordTimestamp,
    };
    use tempfile::tempdir;
    use uuid::Uuid;

    fn create_test_pool() -> Pool {
        let dir = tempdir().unwrap();
        let db_path = dir.path().join("test.db");
        let pool = Pool::with_path(&db_path).unwrap();
        crate::migrations::migrate(&pool).unwrap();
        pool
    }

    fn create_test_meeting() -> MeetingRecord {
        let meeting_id = MeetingId::new();
        let speaker_id = SpeakerId::new();
        let segment_id = Uuid::new_v4();
        let now = Utc::now();

        let mut metadata = HashMap::new();
        metadata.insert("audio_path".to_string(), "/path/to/audio.wav".to_string());
        metadata.insert("model_tier".to_string(), "base".to_string());
        metadata.insert("model_version".to_string(), "1.0".to_string());
        metadata.insert("extraction_prompt_version".to_string(), "1".to_string());

        MeetingRecord {
            id: meeting_id,
            title: "Test Meeting".to_string(),
            started_at: Some(now),
            ended_at: Some(now),
            status: MeetingStatus::Recorded,
            metadata,
            created_at: now,
            updated_at: now,
            speakers: vec![Speaker {
                id: speaker_id,
                name: Some("Speaker 1".to_string()),
                label: "Speaker 1".to_string(),
                is_known: true,
            }],
            segments: vec![TranscriptSegment {
                id: segment_id,
                speaker_id: Some(speaker_id),
                start_ms: 0,
                end_ms: 5000,
                text: "Hello world this is a test".to_string(),
                confidence: 0.95,
                language: Some("en".to_string()),
                words: vec![
                    WordTimestamp {
                        word: "Hello".to_string(),
                        start_ms: 0,
                        end_ms: 1000,
                        confidence: 0.95,
                    },
                    WordTimestamp {
                        word: "world".to_string(),
                        start_ms: 1000,
                        end_ms: 2000,
                        confidence: 0.95,
                    },
                ],
                created_at: now,
            }],
            decisions: vec![Decision::new(
                "We decided to proceed".to_string(),
                vec![EvidenceSpan::new(
                    segment_id,
                    0,
                    5000,
                    "Hello world this is a test".to_string(),
                    0.95,
                )],
                Certainty::Explicit,
            )],
            action_items: vec![ActionItem::new(
                "Follow up on action".to_string(),
                vec![EvidenceSpan::new(
                    segment_id,
                    0,
                    5000,
                    "Hello world this is a test".to_string(),
                    0.95,
                )],
                Certainty::Inferred,
            )],
            topics: vec![Topic::new(
                "Testing".to_string(),
                "Test topic summary".to_string(),
                vec![EvidenceSpan::new(
                    segment_id,
                    0,
                    5000,
                    "Hello world this is a test".to_string(),
                    0.95,
                )],
                0,
                5000,
            )],
            summary: None,
            duration_ms: 0,
        }
    }

    // ========================================================================
    // Test: CRUD Operations
    // ========================================================================

    #[test]
    fn test_crud_create_get() {
        let pool = create_test_pool();
        let repo = MeetingRepository::new(pool.clone());
        let meeting = create_test_meeting();

        repo.create(&meeting).unwrap();
        let loaded = repo.get(&meeting.id).unwrap().unwrap();

        assert_eq!(loaded.id, meeting.id);
        assert_eq!(loaded.title, meeting.title);
        assert_eq!(loaded.status, meeting.status);
    }

    #[test]
    fn test_crud_update() {
        let pool = create_test_pool();
        let repo = MeetingRepository::new(pool.clone());
        let mut meeting = create_test_meeting();

        repo.create(&meeting).unwrap();

        meeting.title = "Updated Title".to_string();
        meeting.status = MeetingStatus::Transcribed;
        meeting.updated_at = Utc::now();
        repo.update(&meeting).unwrap();

        let loaded = repo.get(&meeting.id).unwrap().unwrap();
        assert_eq!(loaded.title, "Updated Title");
        assert_eq!(loaded.status, MeetingStatus::Transcribed);
    }

    #[test]
    fn test_crud_delete() {
        let pool = create_test_pool();
        let repo = MeetingRepository::new(pool.clone());
        let meeting = create_test_meeting();

        repo.create(&meeting).unwrap();
        repo.delete(&meeting.id).unwrap();

        let loaded = repo.get(&meeting.id).unwrap();
        assert!(loaded.is_none());
    }

    #[test]
    fn test_crud_list() {
        let pool = create_test_pool();
        let repo = MeetingRepository::new(pool.clone());

        let mut meeting1 = create_test_meeting();
        meeting1.title = "Meeting 1".to_string();
        let mut meeting2 = create_test_meeting();
        meeting2.title = "Meeting 2".to_string();

        repo.create(&meeting1).unwrap();
        repo.create(&meeting2).unwrap();

        let meetings = repo.list().unwrap();
        assert_eq!(meetings.len(), 2);
        // Ordered by started_at DESC
        assert_eq!(meetings[0].title, "Meeting 2");
        assert_eq!(meetings[1].title, "Meeting 1");
    }

    // ========================================================================
    // Test: Full Graph Round-Trip (save_complete_meeting / load_complete_meeting)
    // ========================================================================

    #[test]
    fn test_full_graph_round_trip() {
        let pool = create_test_pool();
        let repo = MeetingRepository::new(pool);
        let meeting = create_test_meeting();

        repo.save_complete_meeting(&meeting).unwrap();
        let loaded = repo.load_complete_meeting(&meeting.id).unwrap().unwrap();

        // Verify meeting
        assert_eq!(loaded.id, meeting.id);
        assert_eq!(loaded.title, meeting.title);
        assert_eq!(loaded.status, meeting.status);

        // Verify speakers
        assert_eq!(loaded.speakers.len(), 1);
        assert_eq!(loaded.speakers[0].label, "Speaker 1");

        // Verify transcript with words
        assert_eq!(loaded.segments.len(), 1);
        assert_eq!(loaded.segments[0].text, "Hello world this is a test");
        assert_eq!(loaded.segments[0].words.len(), 2);

        // Verify decisions
        assert_eq!(loaded.decisions.len(), 1);
        assert_eq!(loaded.decisions[0].text, "We decided to proceed");
        assert_eq!(loaded.decisions[0].certainty, Certainty::Explicit);
        assert_eq!(loaded.decisions[0].evidence.len(), 1);

        // Verify action items
        assert_eq!(loaded.action_items.len(), 1);
        assert_eq!(loaded.action_items[0].text, "Follow up on action");
        assert_eq!(loaded.action_items[0].certainty, Certainty::Inferred);
        assert_eq!(loaded.action_items[0].status, ActionItemStatus::Pending);

        // Verify topics
        assert_eq!(loaded.topics.len(), 1);
        assert_eq!(loaded.topics[0].name, "Testing");
        assert_eq!(loaded.topics[0].start_ms, 0);
        assert_eq!(loaded.topics[0].end_ms, 5000);
    }

    // ========================================================================
    // Test: Graph Replacement Semantics
    // ========================================================================

    #[test]
    fn test_graph_replacement_on_second_save() {
        let pool = create_test_pool();
        let repo = MeetingRepository::new(pool);
        let mut meeting = create_test_meeting();

        // First save
        repo.save_complete_meeting(&meeting).unwrap();

        // Modify: add new speaker, new segment, new decision, new action item, new topic
        let new_speaker_id = SpeakerId::new();
        let new_segment_id = Uuid::new_v4();
        let now = Utc::now();

        meeting.speakers.push(Speaker {
            id: new_speaker_id,
            name: Some("Speaker 2".to_string()),
            label: "Speaker 2".to_string(),
            is_known: true,
        });

        meeting.segments.push(TranscriptSegment {
            id: new_segment_id,
            speaker_id: Some(new_speaker_id),
            start_ms: 5000,
            end_ms: 10000,
            text: "Second segment here".to_string(),
            confidence: 0.9,
            language: Some("en".to_string()),
            words: vec![],
            created_at: now,
        });

        meeting.decisions.push(Decision::new(
            "Second decision".to_string(),
            vec![EvidenceSpan::new(
                new_segment_id,
                5000,
                10000,
                "Second segment here".to_string(),
                0.9,
            )],
            Certainty::Inferred,
        ));

        meeting.action_items.push(ActionItem::new(
            "Second action".to_string(),
            vec![EvidenceSpan::new(
                new_segment_id,
                5000,
                10000,
                "Second segment here".to_string(),
                0.9,
            )],
            Certainty::Explicit,
        ));

        meeting.topics.push(Topic::new(
            "Second Topic".to_string(),
            "Second summary".to_string(),
            vec![EvidenceSpan::new(
                new_segment_id,
                5000,
                10000,
                "Second segment here".to_string(),
                0.9,
            )],
            5000,
            10000,
        ));

        meeting.updated_at = Utc::now();

        // Second save (should replace all children)
        repo.save_complete_meeting(&meeting).unwrap();

        // Load and verify replacement (not append)
        let loaded = repo.load_complete_meeting(&meeting.id).unwrap().unwrap();

        assert_eq!(loaded.speakers.len(), 2);
        assert_eq!(loaded.segments.len(), 2);
        assert_eq!(loaded.decisions.len(), 2);
        assert_eq!(loaded.action_items.len(), 2);
        assert_eq!(loaded.topics.len(), 2);
    }

    // ========================================================================
    // Test: Integrity/Validation
    // ========================================================================

    #[test]
    fn test_evidence_validation_rejects_mismatch() {
        let pool = create_test_pool();
        let repo = MeetingRepository::new(pool);
        let mut meeting = create_test_meeting();
        let segment_id = meeting.segments[0].id;

        // Create decision with mismatched evidence text
        meeting.decisions[0] = Decision::new(
            "Bad decision".to_string(),
            vec![EvidenceSpan::new(
                segment_id,
                0,
                5000,
                "THIS TEXT DOES NOT MATCH".to_string(), // Case mismatch
                0.95,
            )],
            Certainty::Explicit,
        );

        let result = repo.save_complete_meeting(&meeting);
        assert!(result.is_err());
        assert!(result.unwrap_err().to_string().contains("Text mismatch"));
    }

    #[test]
    fn test_evidence_validation_rejects_time_range_mismatch() {
        let pool = create_test_pool();
        let repo = MeetingRepository::new(pool);
        let mut meeting = create_test_meeting();
        let segment_id = meeting.segments[0].id;

        // Create decision with time range outside segment
        meeting.decisions[0] = Decision::new(
            "Bad decision".to_string(),
            vec![EvidenceSpan::new(
                segment_id,
                0,    // Same start but we'll make end exceed
                6000, // Beyond segment end (5000)
                "Hello world this is a test".to_string(),
                0.95,
            )],
            Certainty::Explicit,
        );

        let result = repo.save_complete_meeting(&meeting);
        assert!(result.is_err());
        assert!(result
            .unwrap_err()
            .to_string()
            .contains("Time range mismatch"));
    }

    #[test]
    fn test_evidence_validation_rejects_missing_segment() {
        let pool = create_test_pool();
        let repo = MeetingRepository::new(pool);
        let mut meeting = create_test_meeting();

        // Create decision referencing non-existent segment
        meeting.decisions[0] = Decision::new(
            "Bad decision".to_string(),
            vec![EvidenceSpan::new(
                Uuid::new_v4(), // Non-existent segment
                0,
                5000,
                "Some text".to_string(),
                0.95,
            )],
            Certainty::Explicit,
        );

        let result = repo.save_complete_meeting(&meeting);
        assert!(result.is_err());
        assert!(result.unwrap_err().to_string().contains("Missing segment"));
    }

    // ========================================================================
    // Test: Constraints and Triggers
    // ========================================================================

    #[test]
    fn test_decisions_limit_trigger() {
        let pool = create_test_pool();
        let repo = MeetingRepository::new(pool);
        let mut meeting = create_test_meeting();
        let segment_id = meeting.segments[0].id;

        // Add 50 decisions (max allowed)
        meeting.decisions = (0..50)
            .map(|i| {
                Decision::new(
                    format!("Decision {}", i),
                    vec![EvidenceSpan::new(
                        segment_id,
                        0,
                        5000,
                        "Hello world this is a test".to_string(),
                        0.95,
                    )],
                    Certainty::Explicit,
                )
            })
            .collect();

        // Should succeed
        repo.save_complete_meeting(&meeting).unwrap();

        // Add 51st decision - should fail due to trigger
        meeting.decisions.push(Decision::new(
            "Extra decision".to_string(),
            vec![EvidenceSpan::new(
                segment_id,
                0,
                5000,
                "Hello world this is a test".to_string(),
                0.95,
            )],
            Certainty::Explicit,
        ));

        let result = repo.save_complete_meeting(&meeting);
        assert!(result.is_err());
        assert!(result
            .unwrap_err()
            .to_string()
            .contains("max 50 decisions per meeting"));
    }

    #[test]
    fn test_action_items_limit_trigger() {
        let pool = create_test_pool();
        let repo = MeetingRepository::new(pool);
        let mut meeting = create_test_meeting();
        let segment_id = meeting.segments[0].id;

        // Add 50 action items (max allowed)
        meeting.action_items = (0..50)
            .map(|i| {
                ActionItem::new(
                    format!("Action {}", i),
                    vec![EvidenceSpan::new(
                        segment_id,
                        0,
                        5000,
                        "Hello world this is a test".to_string(),
                        0.95,
                    )],
                    Certainty::Inferred,
                )
            })
            .collect();

        repo.save_complete_meeting(&meeting).unwrap();

        // Add 51st action item - should fail
        meeting.action_items.push(ActionItem::new(
            "Extra action".to_string(),
            vec![EvidenceSpan::new(
                segment_id,
                0,
                5000,
                "Hello world this is a test".to_string(),
                0.95,
            )],
            Certainty::Inferred,
        ));

        let result = repo.save_complete_meeting(&meeting);
        assert!(result.is_err());
        assert!(result
            .unwrap_err()
            .to_string()
            .contains("max 50 action items per meeting"));
    }

    #[test]
    fn test_topics_limit_trigger() {
        let pool = create_test_pool();
        let repo = MeetingRepository::new(pool);
        let mut meeting = create_test_meeting();
        let segment_id = meeting.segments[0].id;

        // Add 20 topics (max allowed)
        meeting.topics = (0..20)
            .map(|i| {
                Topic::new(
                    format!("Topic {}", i),
                    "Summary".to_string(),
                    vec![EvidenceSpan::new(
                        segment_id,
                        0,
                        5000,
                        "Hello world this is a test".to_string(),
                        0.95,
                    )],
                    0,
                    5000,
                )
            })
            .collect();

        repo.save_complete_meeting(&meeting).unwrap();

        // Add 21st topic - should fail
        meeting.topics.push(Topic::new(
            "Extra topic".to_string(),
            "Summary".to_string(),
            vec![EvidenceSpan::new(
                segment_id,
                0,
                5000,
                "Hello world this is a test".to_string(),
                0.95,
            )],
            0,
            5000,
        ));

        let result = repo.save_complete_meeting(&meeting);
        assert!(result.is_err());
        assert!(result
            .unwrap_err()
            .to_string()
            .contains("max 20 topics per meeting"));
    }

    #[test]
    fn test_meeting_status_check_constraint() {
        let pool = create_test_pool();
        let repo = MeetingRepository::new(pool.clone());
        let meeting = create_test_meeting();
        repo.save_complete_meeting(&meeting).unwrap();

        // Manually try to insert invalid status via raw SQL
        let conn = pool.get().unwrap();
        let result = conn.execute(
            "INSERT INTO meetings (id, title, started_at, status, created_at, updated_at) VALUES (?, ?, ?, ?, ?, ?)",
            params![
                Uuid::new_v4().to_string(),
                "Bad Status".to_string(),
                Utc::now().to_rfc3339(),
                "InvalidStatus",
                Utc::now().to_rfc3339(),
                Utc::now().to_rfc3339(),
            ],
        );
        assert!(result.is_err());
    }

    #[test]
    fn test_certainty_check_constraint() {
        let pool = create_test_pool();
        let repo = MeetingRepository::new(pool.clone());
        let meeting = create_test_meeting();
        repo.save_complete_meeting(&meeting).unwrap();

        // Try to insert invalid certainty
        let conn = pool.get().unwrap();
        let result = conn.execute(
            "INSERT INTO decisions (id, meeting_id, text, evidence_json, certainty, speaker_id, timestamp_ms, created_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
            params![
                Uuid::new_v4().to_string(),
                meeting.id.0.to_string(),
                "Test".to_string(),
                "[]",
                "InvalidCertainty",
                "speaker-1",
                1000,
                Utc::now().to_rfc3339(),
            ],
        );
        assert!(result.is_err());
    }

    #[test]
    fn test_action_item_status_check_constraint() {
        let pool = create_test_pool();
        let repo = MeetingRepository::new(pool.clone());
        let meeting = create_test_meeting();
        repo.save_complete_meeting(&meeting).unwrap();

        // Try to insert invalid action item status
        let conn = pool.get().unwrap();
        let result = conn.execute(
            "INSERT INTO action_items (id, meeting_id, text, evidence_json, certainty, speaker_id, timestamp_ms, status, assignee, due_date, created_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
            params![
                Uuid::new_v4().to_string(),
                meeting.id.0.to_string(),
                "Test".to_string(),
                "[]",
                "Explicit",
                "speaker-1",
                1000,
                "InvalidStatus",
                "assignee",
                "",
                Utc::now().to_rfc3339(),
            ],
        );
        assert!(result.is_err());
    }

    // ========================================================================
    // Test: FK and Cascade Deletion
    // ========================================================================

    #[test]
    fn test_cascade_delete_meeting_removes_children() {
        let pool = create_test_pool();
        let repo = MeetingRepository::new(pool.clone());
        let meeting = create_test_meeting();

        repo.save_complete_meeting(&meeting).unwrap();

        // Verify children exist
        let conn = pool.get().unwrap();
        let speakers: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM speakers WHERE meeting_id = ?",
                params![meeting.id.0.to_string()],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(speakers, 1);

        // Delete meeting
        repo.delete(&meeting.id).unwrap();

        // Verify children are gone (cascade)
        let speakers: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM speakers WHERE meeting_id = ?",
                params![meeting.id.0.to_string()],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(speakers, 0);

        let segments: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM segments WHERE meeting_id = ?",
                params![meeting.id.0.to_string()],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(segments, 0);

        let decisions: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM decisions WHERE meeting_id = ?",
                params![meeting.id.0.to_string()],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(decisions, 0);
    }

    #[test]
    fn test_cascade_delete_segment_removes_words() {
        let pool = create_test_pool();
        let repo = MeetingRepository::new(pool.clone());
        let meeting = create_test_meeting();

        repo.save_complete_meeting(&meeting).unwrap();

        let conn = pool.get().unwrap();
        let segment_id = meeting.segments[0].id.to_string();

        // Verify segment exists
        let segments: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM segments WHERE id = ?",
                params![segment_id],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(segments, 1);

        // Delete segment
        conn.execute("DELETE FROM segments WHERE id = ?", params![segment_id])
            .unwrap();

        // Verify segment is gone
        let segments: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM segments WHERE id = ?",
                params![segment_id],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(segments, 0);
    }

    // ========================================================================
    // Test: Rollback Proof (Transaction Atomicity)
    // ========================================================================

    #[test]
    fn test_transaction_rollback_on_evidence_failure() {
        let pool = create_test_pool();
        let repo = MeetingRepository::new(pool);
        let mut meeting = create_test_meeting();

        // First save succeeds
        repo.save_complete_meeting(&meeting).unwrap();

        // Modify to cause validation failure on second save
        let segment_id = meeting.segments[0].id;
        meeting.decisions[0] = Decision::new(
            "Bad decision".to_string(),
            vec![EvidenceSpan::new(
                segment_id,
                0,
                5000,
                "MISMATCH".to_string(), // Text mismatch
                0.95,
            )],
            Certainty::Explicit,
        );

        // Second save should fail
        let result = repo.save_complete_meeting(&meeting);
        assert!(result.is_err());

        // Verify original data is intact (rollback worked)
        let loaded = repo.load_complete_meeting(&meeting.id).unwrap().unwrap();
        assert_eq!(loaded.decisions[0].text, "We decided to proceed"); // Original text
        assert_eq!(loaded.decisions.len(), 1);
    }

    #[test]
    fn test_transaction_rollback_on_constraint_failure() {
        let pool = create_test_pool();
        let repo = MeetingRepository::new(pool);
        let mut meeting = create_test_meeting();
        let segment_id = meeting.segments[0].id;

        // First save succeeds
        repo.save_complete_meeting(&meeting).unwrap();

        // Add 51 decisions to trigger constraint violation
        meeting.decisions = (0..51)
            .map(|i| {
                Decision::new(
                    format!("Decision {}", i),
                    vec![EvidenceSpan::new(
                        segment_id,
                        0,
                        5000,
                        "Hello world this is a test".to_string(),
                        0.95,
                    )],
                    Certainty::Explicit,
                )
            })
            .collect();

        // Save should fail due to trigger
        let result = repo.save_complete_meeting(&meeting);
        assert!(result.is_err());

        // Verify original data is intact (only 1 decision)
        let loaded = repo.load_complete_meeting(&meeting.id).unwrap().unwrap();
        assert_eq!(loaded.decisions.len(), 1);
        assert_eq!(loaded.decisions[0].text, "We decided to proceed");
    }
}
