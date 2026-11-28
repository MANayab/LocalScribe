//! Database migration module — CORRECTED architecture.
//!
//! Key corrections from previous version:
//! - SQLite WAL mode with busy_timeout and synchronous=NORMAL
//! - Proper FK enforcement via PRAGMA foreign_keys=ON
//! - Check constraints at DB level for SPEC limits
//! - Single migration function (no versioning complexity for v1)
//! - Meeting, Speaker, Segment, Decision, ActionItem, Topic tables

use crate::pool::Pool;
use anyhow::{Context, Result};
use rusqlite::Connection;

/// Run all migrations to bring database to current schema version.
/// This is idempotent - safe to call multiple times.
pub fn migrate(pool: &Pool) -> Result<()> {
    let conn = pool.get()?;
    migrate_conn(&conn)
}

/// Run migrations on a raw connection (for testing with temp DBs).
pub fn migrate_conn(conn: &Connection) -> Result<()> {
    // Helper to execute a pragma that may or may not return rows
    let exec_pragma = |conn: &Connection, sql: &str| -> Result<()> {
        // Try execute first; if it returns rows, fall back to prepare + query and consume them
        match conn.execute(sql, []) {
            Ok(_) => Ok(()),
            Err(e) => {
                if e.to_string().contains("Execute returned results") {
                    let mut stmt = conn.prepare(sql)?;
                    let mut rows = stmt.query([])?;
                    while rows.next()?.is_some() {}
                    Ok(())
                } else {
                    Err(e).context(format!("Failed to execute pragma: {}", sql))
                }
            }
        }
    };

    // Enable WAL mode for better concurrency - returns a row
    exec_pragma(conn, "PRAGMA journal_mode = WAL")?;

    // Other pragmas - may or may not return rows depending on SQLite version
    exec_pragma(conn, "PRAGMA busy_timeout = 5000")?;
    exec_pragma(conn, "PRAGMA synchronous = NORMAL")?;
    exec_pragma(conn, "PRAGMA foreign_keys = ON")?;

    // Create schema_version table for tracking
    conn.execute(
        "CREATE TABLE IF NOT EXISTS schema_version (
            version INTEGER PRIMARY KEY,
            applied_at TEXT NOT NULL DEFAULT (datetime('now'))
        )",
        [],
    )
    .context("Failed to create schema_version table")?;

    // Get current version
    let current_version: i64 = conn
        .query_row(
            "SELECT COALESCE(MAX(version), 0) FROM schema_version",
            [],
            |row| row.get(0),
        )
        .context("Failed to read schema version")?;

    // Migration 1: Initial schema
    if current_version < 1 {
        apply_migration_1(conn)?;
        conn.execute("INSERT INTO schema_version (version) VALUES (1)", [])
            .context("Failed to record migration 1")?;
    }

    // Future migrations would go here as version checks

    Ok(())
}

fn apply_migration_1(conn: &Connection) -> Result<()> {
    // Meetings table
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS meetings (
            id TEXT PRIMARY KEY,              -- UUID
            title TEXT NOT NULL,
            status TEXT NOT NULL CHECK (status IN ('Recorded','Transcribed','Summarized')),
            created_at TEXT NOT NULL,         -- ISO8601 UTC
            updated_at TEXT NOT NULL,
            started_at TEXT,                  -- nullable
            ended_at TEXT,                    -- nullable
            duration_ms INTEGER NOT NULL DEFAULT 0,
            summary TEXT,                     -- nullable
            metadata_json TEXT NOT NULL DEFAULT '{}' -- JSON object
        )",
    )
    .context("Failed to create meetings table")?;

    // Speakers table
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS speakers (
            id TEXT PRIMARY KEY,              -- UUID
            meeting_id TEXT NOT NULL REFERENCES meetings(id) ON DELETE CASCADE,
            name TEXT,                        -- nullable, known speaker name
            label TEXT NOT NULL,              -- e.g., 'Speaker 1', 'John', 'Unknown'
            is_known INTEGER NOT NULL DEFAULT 0, -- boolean
            created_at TEXT NOT NULL DEFAULT (datetime('now'))
        )",
    )
    .context("Failed to create speakers table")?;

    // Index for speaker lookups by meeting
    conn.execute(
        "CREATE INDEX IF NOT EXISTS idx_speakers_meeting ON speakers(meeting_id)",
        [],
    )
    .context("Failed to create speakers index")?;

    // Segments table (transcript segments)
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS segments (
            id TEXT PRIMARY KEY,              -- UUID
            meeting_id TEXT NOT NULL REFERENCES meetings(id) ON DELETE CASCADE,
            speaker_id TEXT REFERENCES speakers(id) ON DELETE SET NULL,
            start_ms INTEGER NOT NULL,
            end_ms INTEGER NOT NULL,
            text TEXT NOT NULL,
            confidence REAL NOT NULL CHECK (confidence >= 0.0 AND confidence <= 1.0),
            language TEXT,                    -- nullable, e.g., 'en'
            words_json TEXT NOT NULL DEFAULT '[]', -- JSON array of WordTimestamp
            created_at TEXT NOT NULL DEFAULT (datetime('now'))
        )",
    )
    .context("Failed to create segments table")?;

    conn.execute(
        "CREATE INDEX IF NOT EXISTS idx_segments_meeting ON segments(meeting_id)",
        [],
    )
    .context("Failed to create segments meeting index")?;

    conn.execute(
        "CREATE INDEX IF NOT EXISTS idx_segments_speaker ON segments(speaker_id)",
        [],
    )
    .context("Failed to create segments speaker index")?;

    conn.execute(
        "CREATE INDEX IF NOT EXISTS idx_segments_time ON segments(meeting_id, start_ms)",
        [],
    )
    .context("Failed to create segments time index")?;

    // Decisions table
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS decisions (
            id TEXT PRIMARY KEY,              -- UUID
            meeting_id TEXT NOT NULL REFERENCES meetings(id) ON DELETE CASCADE,
            text TEXT NOT NULL,
            certainty TEXT NOT NULL CHECK (certainty IN ('Explicit','Inferred','NeedsReview')),
            speaker_id TEXT REFERENCES speakers(id) ON DELETE SET NULL,
            timestamp_ms INTEGER NOT NULL,
            evidence_json TEXT NOT NULL DEFAULT '[]', -- JSON array of EvidenceSpan
            created_at TEXT NOT NULL DEFAULT (datetime('now'))
        )",
    )
    .context("Failed to create decisions table")?;

    conn.execute(
        "CREATE INDEX IF NOT EXISTS idx_decisions_meeting ON decisions(meeting_id)",
        [],
    )
    .context("Failed to create decisions index")?;

    // SPEC constraint: max 50 decisions per meeting
    conn.execute_batch(
        "CREATE TRIGGER IF NOT EXISTS trg_decisions_max_50
         BEFORE INSERT ON decisions
         FOR EACH ROW
         WHEN (SELECT COUNT(*) FROM decisions WHERE meeting_id = NEW.meeting_id) >= 50
         BEGIN
             SELECT RAISE(ABORT, 'max 50 decisions per meeting');
         END;",
    )
    .context("Failed to create decisions max trigger")?;

    // Action Items table
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS action_items (
            id TEXT PRIMARY KEY,              -- UUID
            meeting_id TEXT NOT NULL REFERENCES meetings(id) ON DELETE CASCADE,
            text TEXT NOT NULL,
            assignee TEXT,                    -- nullable
            due_date TEXT,                    -- nullable, ISO8601
            certainty TEXT NOT NULL CHECK (certainty IN ('Explicit','Inferred','NeedsReview')),
            speaker_id TEXT REFERENCES speakers(id) ON DELETE SET NULL,
            timestamp_ms INTEGER NOT NULL,
            status TEXT NOT NULL CHECK (status IN ('Pending','NeedsReview')),
            evidence_json TEXT NOT NULL DEFAULT '[]', -- JSON array of EvidenceSpan
            created_at TEXT NOT NULL DEFAULT (datetime('now'))
        )",
    )
    .context("Failed to create action_items table")?;

    conn.execute(
        "CREATE INDEX IF NOT EXISTS idx_action_items_meeting ON action_items(meeting_id)",
        [],
    )
    .context("Failed to create action_items index")?;

    // SPEC constraint: max 50 action items per meeting
    conn.execute_batch(
        "CREATE TRIGGER IF NOT EXISTS trg_action_items_max_50
         BEFORE INSERT ON action_items
         FOR EACH ROW
         WHEN (SELECT COUNT(*) FROM action_items WHERE meeting_id = NEW.meeting_id) >= 50
         BEGIN
             SELECT RAISE(ABORT, 'max 50 action items per meeting');
         END;",
    )
    .context("Failed to create action_items max trigger")?;

    // Topics table
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS topics (
            id TEXT PRIMARY KEY,              -- UUID
            meeting_id TEXT NOT NULL REFERENCES meetings(id) ON DELETE CASCADE,
            name TEXT NOT NULL,
            summary TEXT NOT NULL,
            start_ms INTEGER NOT NULL,
            end_ms INTEGER NOT NULL,
            keywords_json TEXT NOT NULL DEFAULT '[]', -- JSON array of strings
            evidence_json TEXT NOT NULL DEFAULT '[]', -- JSON array of EvidenceSpan
            created_at TEXT NOT NULL DEFAULT (datetime('now'))
        )",
    )
    .context("Failed to create topics table")?;

    conn.execute(
        "CREATE INDEX IF NOT EXISTS idx_topics_meeting ON topics(meeting_id)",
        [],
    )
    .context("Failed to create topics index")?;

    // SPEC constraint: max 20 topics per meeting
    conn.execute_batch(
        "CREATE TRIGGER IF NOT EXISTS trg_topics_max_20
         BEFORE INSERT ON topics
         FOR EACH ROW
         WHEN (SELECT COUNT(*) FROM topics WHERE meeting_id = NEW.meeting_id) >= 20
         BEGIN
             SELECT RAISE(ABORT, 'max 20 topics per meeting');
         END;",
    )
    .context("Failed to create topics max trigger")?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use rusqlite::Connection;
    use tempfile::tempdir;

    #[test]
    fn test_migrate_creates_all_tables() {
        let dir = tempdir().unwrap();
        let db_path = dir.path().join("test.db");
        let conn = Connection::open(&db_path).unwrap();

        migrate_conn(&conn).unwrap();

        // Verify all tables exist
        let tables: Vec<String> = conn
            .prepare("SELECT name FROM sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite_%' AND name != 'schema_version'")
            .unwrap()
            .query_map([], |row| row.get(0))
            .unwrap()
            .collect::<Result<Vec<_>, _>>()
            .unwrap();

        assert!(tables.contains(&"meetings".to_string()));
        assert!(tables.contains(&"speakers".to_string()));
        assert!(tables.contains(&"segments".to_string()));
        assert!(tables.contains(&"decisions".to_string()));
        assert!(tables.contains(&"action_items".to_string()));
        assert!(tables.contains(&"topics".to_string()));
    }

    #[test]
    fn test_migrate_idempotent() {
        let dir = tempdir().unwrap();
        let db_path = dir.path().join("test.db");
        let conn = Connection::open(&db_path).unwrap();

        migrate_conn(&conn).unwrap();
        migrate_conn(&conn).unwrap(); // Second call should not fail

        let version: i64 = conn
            .query_row("SELECT MAX(version) FROM schema_version", [], |row| {
                row.get(0)
            })
            .unwrap();
        assert_eq!(version, 1);
    }

    #[test]
    fn test_wal_mode_enabled() {
        let dir = tempdir().unwrap();
        let db_path = dir.path().join("test.db");
        let conn = Connection::open(&db_path).unwrap();

        migrate_conn(&conn).unwrap();

        let mode: String = conn
            .query_row("PRAGMA journal_mode", [], |row| row.get(0))
            .unwrap();
        assert_eq!(mode, "wal");
    }

    #[test]
    fn test_foreign_keys_enforced() {
        let dir = tempdir().unwrap();
        let db_path = dir.path().join("test.db");
        let conn = Connection::open(&db_path).unwrap();

        migrate_conn(&conn).unwrap();

        // Try to insert speaker with non-existent meeting - should fail
        let result = conn.execute(
            "INSERT INTO speakers (id, meeting_id, label, is_known) VALUES (?, ?, ?, ?)",
            rusqlite::params!["speaker-1", "non-existent-meeting", "Test", 0],
        );
        assert!(result.is_err());
    }

    #[test]
    fn test_decision_max_50_constraint() {
        let dir = tempdir().unwrap();
        let db_path = dir.path().join("test.db");
        let conn = Connection::open(&db_path).unwrap();

        migrate_conn(&conn).unwrap();

        // Insert meeting
        conn.execute(
            "INSERT INTO meetings (id, title, status, created_at, updated_at) VALUES (?, ?, ?, ?, ?)",
            rusqlite::params!["meeting-1", "Test", "Recorded", "2024-01-01T00:00:00Z", "2024-01-01T00:00:00Z"],
        ).unwrap();

        // Insert 50 decisions - should succeed
        for i in 0..50 {
            conn.execute(
                "INSERT INTO decisions (id, meeting_id, text, certainty, timestamp_ms) VALUES (?, ?, ?, ?, ?)",
                rusqlite::params![format!("dec-{}", i), "meeting-1", format!("Decision {}", i), "Explicit", 1000],
            ).unwrap();
        }

        // 51st should fail
        let result = conn.execute(
            "INSERT INTO decisions (id, meeting_id, text, certainty, timestamp_ms) VALUES (?, ?, ?, ?, ?)",
            rusqlite::params!["dec-51", "meeting-1", "Decision 51", "Explicit", 1000],
        );
        assert!(result.is_err());
    }

    #[test]
    fn test_action_item_max_50_constraint() {
        let dir = tempdir().unwrap();
        let db_path = dir.path().join("test.db");
        let conn = Connection::open(&db_path).unwrap();

        migrate_conn(&conn).unwrap();

        conn.execute(
            "INSERT INTO meetings (id, title, status, created_at, updated_at) VALUES (?, ?, ?, ?, ?)",
            rusqlite::params!["meeting-1", "Test", "Recorded", "2024-01-01T00:00:00Z", "2024-01-01T00:00:00Z"],
        ).unwrap();

        for i in 0..50 {
            conn.execute(
                "INSERT INTO action_items (id, meeting_id, text, certainty, status, timestamp_ms) VALUES (?, ?, ?, ?, ?, ?)",
                rusqlite::params![format!("ai-{}", i), "meeting-1", format!("Action {}", i), "Inferred", "Pending", 1000],
            ).unwrap();
        }

        let result = conn.execute(
            "INSERT INTO action_items (id, meeting_id, text, certainty, status, timestamp_ms) VALUES (?, ?, ?, ?, ?, ?)",
            rusqlite::params!["ai-51", "meeting-1", "Action 51", "Inferred", "Pending", 1000],
        );
        assert!(result.is_err());
    }

    #[test]
    fn test_topic_max_20_constraint() {
        let dir = tempdir().unwrap();
        let db_path = dir.path().join("test.db");
        let conn = Connection::open(&db_path).unwrap();

        migrate_conn(&conn).unwrap();

        conn.execute(
            "INSERT INTO meetings (id, title, status, created_at, updated_at) VALUES (?, ?, ?, ?, ?)",
            rusqlite::params!["meeting-1", "Test", "Recorded", "2024-01-01T00:00:00Z", "2024-01-01T00:00:00Z"],
        ).unwrap();

        for i in 0..20 {
            conn.execute(
                "INSERT INTO topics (id, meeting_id, name, summary, start_ms, end_ms) VALUES (?, ?, ?, ?, ?, ?)",
                rusqlite::params![format!("topic-{}", i), "meeting-1", format!("Topic {}", i), "Summary", 0, 1000],
            ).unwrap();
        }

        let result = conn.execute(
            "INSERT INTO topics (id, meeting_id, name, summary, start_ms, end_ms) VALUES (?, ?, ?, ?, ?, ?)",
            rusqlite::params!["topic-21", "meeting-1", "Topic 21", "Summary", 0, 1000],
        );
        assert!(result.is_err());
    }

    #[test]
    fn test_meeting_status_check_constraint() {
        let dir = tempdir().unwrap();
        let db_path = dir.path().join("test.db");
        let conn = Connection::open(&db_path).unwrap();

        migrate_conn(&conn).unwrap();

        // Valid statuses
        for status in ["Recorded", "Transcribed", "Summarized"] {
            let id = format!("meeting-{}", status);
            conn.execute(
                "INSERT INTO meetings (id, title, status, created_at, updated_at) VALUES (?, ?, ?, ?, ?)",
                rusqlite::params![id, "Test", status, "2024-01-01T00:00:00Z", "2024-01-01T00:00:00Z"],
            ).unwrap();
        }

        // Invalid status should fail
        let result = conn.execute(
            "INSERT INTO meetings (id, title, status, created_at, updated_at) VALUES (?, ?, ?, ?, ?)",
            rusqlite::params!["meeting-invalid", "Test", "InvalidStatus", "2024-01-01T00:00:00Z", "2024-01-01T00:00:00Z"],
        );
        assert!(result.is_err());
    }

    #[test]
    fn test_certainty_check_constraint() {
        let dir = tempdir().unwrap();
        let db_path = dir.path().join("test.db");
        let conn = Connection::open(&db_path).unwrap();

        migrate_conn(&conn).unwrap();

        conn.execute(
            "INSERT INTO meetings (id, title, status, created_at, updated_at) VALUES (?, ?, ?, ?, ?)",
            rusqlite::params!["meeting-1", "Test", "Recorded", "2024-01-01T00:00:00Z", "2024-01-01T00:00:00Z"],
        ).unwrap();

        // Valid certainties
        for certainty in ["Explicit", "Inferred", "NeedsReview"] {
            let id = format!("dec-{}", certainty);
            conn.execute(
                "INSERT INTO decisions (id, meeting_id, text, certainty, timestamp_ms) VALUES (?, ?, ?, ?, ?)",
                rusqlite::params![id, "meeting-1", "Test", certainty, 1000],
            ).unwrap();
        }

        // Invalid certainty should fail
        let result = conn.execute(
            "INSERT INTO decisions (id, meeting_id, text, certainty, timestamp_ms) VALUES (?, ?, ?, ?, ?)",
            rusqlite::params!["dec-invalid", "meeting-1", "Test", "Invalid", 1000],
        );
        assert!(result.is_err());
    }

    #[test]
    fn test_action_item_status_check_constraint() {
        let dir = tempdir().unwrap();
        let db_path = dir.path().join("test.db");
        let conn = Connection::open(&db_path).unwrap();

        migrate_conn(&conn).unwrap();

        conn.execute(
            "INSERT INTO meetings (id, title, status, created_at, updated_at) VALUES (?, ?, ?, ?, ?)",
            rusqlite::params!["meeting-1", "Test", "Recorded", "2024-01-01T00:00:00Z", "2024-01-01T00:00:00Z"],
        ).unwrap();

        // Valid statuses
        for status in ["Pending", "NeedsReview"] {
            let id = format!("ai-{}", status);
            conn.execute(
                "INSERT INTO action_items (id, meeting_id, text, certainty, status, timestamp_ms) VALUES (?, ?, ?, ?, ?, ?)",
                rusqlite::params![id, "meeting-1", "Test", "Inferred", status, 1000],
            ).unwrap();
        }

        // Invalid status should fail
        let result = conn.execute(
            "INSERT INTO action_items (id, meeting_id, text, certainty, status, timestamp_ms) VALUES (?, ?, ?, ?, ?, ?)",
            rusqlite::params!["ai-invalid", "meeting-1", "Test", "Inferred", "Invalid", 1000],
        );
        assert!(result.is_err());
    }

    #[test]
    fn test_confidence_check_constraint() {
        let dir = tempdir().unwrap();
        let db_path = dir.path().join("test.db");
        let conn = Connection::open(&db_path).unwrap();

        migrate_conn(&conn).unwrap();

        conn.execute(
            "INSERT INTO meetings (id, title, status, created_at, updated_at) VALUES (?, ?, ?, ?, ?)",
            rusqlite::params!["meeting-1", "Test", "Recorded", "2024-01-01T00:00:00Z", "2024-01-01T00:00:00Z"],
        ).unwrap();

        // Valid confidence
        conn.execute(
            "INSERT INTO segments (id, meeting_id, start_ms, end_ms, text, confidence) VALUES (?, ?, ?, ?, ?, ?)",
            rusqlite::params!["seg-1", "meeting-1", 0, 1000, "Test", 0.5],
        ).unwrap();

        // Invalid confidence > 1.0 should fail
        let result = conn.execute(
            "INSERT INTO segments (id, meeting_id, start_ms, end_ms, text, confidence) VALUES (?, ?, ?, ?, ?, ?)",
            rusqlite::params!["seg-2", "meeting-1", 0, 1000, "Test", 1.5],
        );
        assert!(result.is_err());

        // Invalid confidence < 0.0 should fail
        let result = conn.execute(
            "INSERT INTO segments (id, meeting_id, start_ms, end_ms, text, confidence) VALUES (?, ?, ?, ?, ?, ?)",
            rusqlite::params!["seg-3", "meeting-1", 0, 1000, "Test", -0.1],
        );
        assert!(result.is_err());
    }
}
