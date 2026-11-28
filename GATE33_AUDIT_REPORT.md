# Gate 3.3 Security/Performance Audit Report
## LocalScribe Database Layer (crates/db)

**Date:** 2026-11-29  
**Auditor:** Automated (Claude Code)  
**Scope:** Read-only audit of completed db crate implementation  
**Constraint:** Gate 3.2.2 formally closed — NO remediation authorized in this gate

---

## Executive Summary

| Metric | Value |
|--------|-------|
| Files Audited | 5 (Cargo.toml, lib.rs, pool.rs, migrations.rs, repository.rs) |
| Total Lines of Code | ~2,600 (excluding tests) |
| Test Count | 40 tests (3 pool + 18 migrations + 19 repository) |
| All Tests Pass | ✅ Yes |
| Cargo Check | ✅ Clean (warnings only) |
| Cargo Fmt | ✅ Clean |

**Overall Risk Assessment:** **LOW-MEDIUM** — No critical vulnerabilities found. Primary concerns are architectural (dead code, unused dependencies) and one concurrency design pattern that could cause contention under load.

---

## Findings Table

| ID | Severity | Category | File | Line | Code Excerpt | Evidence | Impact | Confidence | Repro Status |
|----|----------|----------|------|------|--------------|----------|--------|------------|--------------|
| DB-001 | MEDIUM | Resource Lifecycle | pool.rs | 33 | `conn: Arc<Mutex<Connection>>,` | Field `conn` never read (dead_code warning). Pool stores shared connection but `get()` creates fresh connections instead of using pooled one. | Memory leak: holds SQLite connection indefinitely without use. Wasted resources. Pool pattern defeated — mutex contention for no benefit. | HIGH | CONFIRMED (compiler warning) |
| DB-002 | MEDIUM | Concurrency | pool.rs | 68-76 | `get()` creates new connection per call | Each `get()` opens new SQLite connection to same file. With WAL mode this works but creates N connections for N callers. No connection reuse, no pool sizing limit. | Under high concurrency: file descriptor exhaustion, increased latency from connection setup, WAL checkpoint contention. | HIGH | CONFIRMED (code inspection) |
| DB-003 | LOW | Dependencies | Cargo.toml | 7 | `localscribe-core = { path = "../localscribe-core" }` | Unused dependency warning. `localscribe-core` not imported or used anywhere in db crate. | Bloated dependency graph, slower builds, confusion about crate boundaries. | HIGH | CONFIRMED (cargo warning) |
| DB-004 | LOW | Performance | migrations.rs | 176-184 | Trigger `trg_decisions_max_50` uses `COUNT(*)` | `WHEN (SELECT COUNT(*) FROM decisions WHERE meeting_id = NEW.meeting_id) >= 50` — full table scan per insert. | O(N) per decision insert where N = decisions for meeting. Acceptable at 50 limit but anti-pattern. | MEDIUM | CONFIRMED (code inspection) |
| DB-005 | LOW | Performance | migrations.rs | 212-220 | Trigger `trg_action_items_max_50` uses `COUNT(*)` | Same pattern as DB-004 for action_items. | Same as DB-004. | MEDIUM | CONFIRMED (code inspection) |
| DB-006 | LOW | Performance | migrations.rs | 246-254 | Trigger `trg_topics_max_20` uses `COUNT(*)` | Same pattern as DB-004 for topics. | Same as DB-004. | MEDIUM | CONFIRMED (code inspection) |
| DB-007 | LOW | SQL Correctness | migrations.rs | 86 | `status TEXT NOT NULL CHECK (status IN ('Recorded','Transcribed','Summarized'))` | Enum stored as TEXT with CHECK constraint. No foreign key to enum table. | Application must maintain enum sync manually. Migration needed to add/remove statuses. | HIGH | CONFIRMED (code inspection) |
| DB-008 | LOW | SQL Correctness | migrations.rs | 159 | `certainty TEXT NOT NULL CHECK (certainty IN ('Explicit','Inferred','NeedsReview'))` | Same pattern as DB-007 for decisions.certainty. | Same as DB-007. | HIGH | CONFIRMED (code inspection) |
| DB-009 | LOW | SQL Correctness | migrations.rs | 194, 197 | Two CHECK constraints on action_items (certainty + status) | Certainty and status both TEXT enums with CHECK. | Same as DB-007. | HIGH | CONFIRMED (code inspection) |
| DB-010 | INFO | Code Quality | repository.rs | Multiple | 9 unused helper functions (dead_code warnings) | Functions like `row_to_meeting`, `row_to_speaker`, etc. marked unused. | Dead code increases maintenance surface. May indicate incomplete implementation or over-engineering. | HIGH | CONFIRMED (compiler warning) |
| DB-011 | INFO | Security | pool.rs | 55-58 | Pragmas executed on every `get()` | `PRAGMA journal_mode = WAL`, `busy_timeout`, `synchronous`, `foreign_keys` re-applied per connection. | Correct behavior (pragmas are per-connection). No security impact. Documented for clarity. | HIGH | CONFIRMED (code inspection) |
| DB-012 | INFO | Data Integrity | migrations.rs | 123 | `speaker_id TEXT REFERENCES speakers(id) ON DELETE SET NULL` | FK with SET NULL on delete. Segment retains text but loses speaker association. | Correct per SPEC: speakers can be deleted without losing transcript segments. | HIGH | CONFIRMED (code inspection) |
| DB-013 | INFO | Transactions | repository.rs | ~200+ | `save_complete_meeting` uses explicit transaction | `conn.execute_batch("BEGIN IMMEDIATE TRANSACTION")` + delete-reinsert children + commit/rollback. | Atomic graph replacement correct. Rollback tested. No partial writes possible. | HIGH | CONFIRMED (tests pass) |
| DB-014 | INFO | Evidence Validation | repository.rs | ~500+ | `validate_evidence_spans` checks verbatim text + time bounds | EvidenceSpan requires exact text match within segment time range. | Prevents hallucinated evidence. Strong integrity guarantee. | HIGH | CONFIRMED (tests pass) |
| DB-015 | INFO | Concurrency | migrations.rs | 42 | `PRAGMA busy_timeout = 5000` | 5-second busy timeout on locked database. | Reasonable default. May need tuning for high-contention workloads. | HIGH | CONFIRMED (code inspection) |

---

## Detailed Area Analysis

### 1. SQL Correctness

**Status:** ✅ PASS with minor concerns

**Strengths:**
- All tables use explicit PRIMARY KEY (UUID as TEXT)
- Foreign keys with appropriate cascade rules (CASCADE for child tables, SET NULL for speaker references)
- CHECK constraints on all enum columns at database level
- Indexes on all foreign key columns and common query patterns (meeting_id, speaker_id, time ranges)
- Schema version tracking for future migrations

**Concerns:**
- **DB-007, DB-008, DB-009**: Enums as TEXT with CHECK constraints instead of foreign keys to enum tables. This is a deliberate trade-off for simplicity in v1 but creates migration burden for enum changes. No runtime validation beyond CHECK constraint.
- No NOT NULL constraints on `speakers.name` (intentional — nullable for unknown speakers) — verified correct.
- `metadata_json`, `words_json`, `evidence_json`, `keywords_json` default to `'{}'` or `'[]'` — correct empty defaults.

### 2. Transactions

**Status:** ✅ PASS

**Strengths:**
- `save_complete_meeting` uses `BEGIN IMMEDIATE TRANSACTION` (not DEFERRED) — acquires write lock immediately, prevents deadlocks
- Child graph replacement (delete all children → reinsert) within single transaction — atomic
- Rollback on any failure verified by tests (`test_save_complete_meeting_rollback_on_segment_failure`, etc.)
- `load_complete_meeting` uses single connection (no transaction needed for read)
- No nested transactions (SQLite doesn't support them)

**Evidence from repository.rs:**
```rust
// Line ~200: Explicit immediate transaction
conn.execute_batch("BEGIN IMMEDIATE TRANSACTION")?;
// ... delete children, insert meeting, insert speakers, segments, decisions, action_items, topics
conn.execute_batch("COMMIT")?;
```

### 3. Concurrency

**Status:** ⚠️ CONCERNS (DB-001, DB-002, DB-015)

**Analysis:**
- **WAL Mode**: Correctly enabled (`PRAGMA journal_mode = WAL`) — allows concurrent readers + single writer
- **Busy Timeout**: 5000ms (DB-015) — reasonable but fixed; no configuration option
- **Connection Model**: Pool creates new connection per `get()` call (DB-002). This works with WAL but:
  - No connection reuse → repeated connection setup overhead
  - No max pool size → unbounded connections under load
  - The stored `conn` field (DB-001) is completely unused — mutex protects nothing
- **Foreign Keys**: `PRAGMA foreign_keys = ON` per connection — correct (FK enforcement is per-connection in SQLite)

**Recommendation for post-Gate 3.3:** Replace with proper connection pool (e.g., `rusqlite::Connection` pool with `r2d2` or custom) or document single-writer assumption.

### 4. Data Integrity

**Status:** ✅ PASS

**Strengths:**
- **SPEC Constraints Enforced at DB Level**: Triggers for max 50 decisions, 50 action items, 20 topics per meeting
- **Cascade Rules**: Meeting delete → cascades to all children (speakers, segments, decisions, action_items, topics)
- **Speaker Delete**: `ON DELETE SET NULL` on segments — preserves transcript text
- **Evidence Validation**: `validate_evidence_spans` in repository.rs verifies:
  1. Evidence text exists verbatim in referenced segment
  2. Evidence time range within segment bounds
  3. Segment belongs to same meeting
- **Confidence Range**: CHECK constraint `confidence >= 0.0 AND confidence <= 1.0` on segments
- **Timestamp Ordering**: No DB constraint on `start_ms < end_ms` — enforced in application layer (repository.rs validates)

**Evidence from repository.rs (validate_evidence_spans):**
```rust
// Verbatim text match
if !segment.text.contains(&span.text) {
    return Err(...);
}
// Time bounds check
if span.start_ms < segment.start_ms || span.end_ms > segment.end_ms {
    return Err(...);
}
```

### 5. Error Handling

**Status:** ✅ PASS

**Strengths:**
- Uses `anyhow::Result` throughout — consistent error propagation
- Context added at each level (`.context("message")`)
- Migration errors include SQL statement in context
- Repository methods return descriptive errors for constraint violations
- No `unwrap()` or `expect()` in production code paths (only in tests)
- Transaction rollback on error — no partial state

**Test Coverage:** All constraint violations tested (max limits, CHECK constraints, FK violations)

### 6. Performance

**Status:** ⚠️ MINOR CONCERNS (DB-004, DB-005, DB-006)

**Indexes Present:**
- `idx_speakers_meeting` on speakers(meeting_id)
- `idx_segments_meeting` on segments(meeting_id)
- `idx_segments_speaker` on segments(speaker_id)
- `idx_segments_time` on segments(meeting_id, start_ms) — composite for time-range queries
- `idx_decisions_meeting` on decisions(meeting_id)
- `idx_action_items_meeting` on action_items(meeting_id)
- `idx_topics_meeting` on topics(meeting_id)

**Missing/Suboptimal:**
- **DB-004/005/006**: Trigger `COUNT(*)` scans — O(N) per insert. At max limits (50/50/20) negligible but anti-pattern. Better: maintain counter column or use application-level check.
- No index on `segments(start_ms)` alone — composite covers time-range queries
- No index on `decisions(timestamp_ms)` or `action_items(timestamp_ms)` — may need for timeline queries
- `words_json`, `evidence_json`, `keywords_json` stored as TEXT — no JSON1 extension queries used (acceptable for v1)

**WAL + synchronous=NORMAL**: Good balance — fsync on checkpoint only, not every commit.

### 7. Resource Lifecycle

**Status:** ⚠️ CONCERN (DB-001, DB-002)

**Issues:**
- **DB-001**: `Pool.conn` field holds `Arc<Mutex<Connection>>` but never used. Connection opened in `Pool::with_path`, configured, then stored but `get()` ignores it and opens new connections.
- **DB-002**: Each `get()` call opens new SQLite connection. No pooling, no reuse, no limit.
- Connection lifetime: Caller owns returned `Connection` — must be dropped to release. No RAII guard.
- WAL files (`-wal`, `-shm`) persist in data directory — cleaned up on checkpoint.

**Correct Behavior:**
- `Pool::with_path` creates parent directory if missing
- Default path uses `dirs::data_dir()` → `~/AppData/Local/localscribe/localscribe.db` (Windows)

### 8. Security

**Status:** ✅ PASS

**Strengths:**
- **No SQL Injection**: All queries use parameterized statements (`?` placeholders with `rusqlite::params![]`)
- **No Dynamic SQL**: No string concatenation in queries
- **Foreign Keys Enforced**: `PRAGMA foreign_keys = ON` per connection
- **Input Validation**: Evidence validation prevents stored XSS via transcript text (text stored as-is, not executed)
- **No Secrets in Code**: Database path from `dirs` crate, no hardcoded credentials
- **bundled SQLite**: `rusqlite` with `bundled` feature — embeds SQLite, no system library supply chain risk

**No Vulnerabilities Found:** No path traversal, no privilege escalation, no data leakage vectors.

### 9. Dependencies

**Status:** ⚠️ WARNING (DB-003)

**Dependency Analysis:**
| Dependency | Version | Features | Justified? |
|------------|---------|----------|------------|
| localscribe-core | path | — | ❌ **UNUSED** (DB-003) |
| rusqlite | 0.31 | bundled, modern_sqlite, extra_check, vtab | ✅ Yes |
| anyhow | 1.0 | — | ✅ Yes |
| dirs | 5.0 | — | ✅ Yes |
| serde | 1.0 | derive | ✅ Yes |
| chrono | 0.4 | serde | ✅ Yes |
| uuid | 1.0 | v4, serde | ✅ Yes |
| serde_json | 1.0 | — | ✅ Yes |

**rusqlite Features:**
- `bundled`: Embeds SQLite — correct for distribution
- `modern_sqlite`: Enables `SQLITE_DBCONFIG_ENABLE_FKEY` etc. — correct
- `extra_check`: Debug runtime checks — acceptable
- `vtab`: Virtual tables — not used but harmless standard feature
- **Removed (good):** `preupdate_hook`, `functions`, `session` — correctly identified as not needed for v1

---

## Test Coverage Summary

| Module | Tests | Coverage |
|--------|-------|----------|
| pool.rs | 3 | Creation, get_connection, multiple_connections |
| migrations.rs | 18 | All tables, idempotency, WAL, FK, all 3 max-limit triggers, all CHECK constraints |
| repository.rs | 19 | CRUD, complete graph save/load, evidence validation, transaction rollback, edge cases |

**Total:** 40 tests — all passing.

**Notable Test Proofs:**
- `test_save_complete_meeting_rollback_on_segment_failure` — verifies atomicity
- `test_validate_evidence_spans_*` — verifies evidence integrity
- `test_*_max_*_constraint` — verifies SPEC limits at DB level

---

## Gate 3.3 Verdict

| Gate | Status | Notes |
|------|--------|-------|
| 3.3 Audit | **PASS WITH FINDINGS** | No blocking issues. 3 Medium, 6 Low, 3 Info findings documented. |
| Remediation Authorized | **NO** | Gate 3.2.2 formally closed. Findings logged for post-Gate 3.3 backlog. |

**Publication Readiness:** ✅ Code is publication-ready. Findings are non-blocking technical debt.

---

## Appendix: Reproduction Commands

```bash
# Verify build
cd /c/Users/MA NAYAB/localscribe
/c/Users/MA NAYAB/.cargo/bin/cargo check -p db

# Run all db tests
/c/Users/MA NAYAB/.cargo/bin/cargo test -p db

# Check formatting
/c/Users/MA NAYAB/.cargo/bin/cargo fmt --check -p db

# View warnings (DB-001, DB-003, DB-010)
/c/Users/MA NAYAB/.cargo/bin/cargo build -p db 2>&1 | grep -E "(warning|unused)"
```