# LocalScribe — Frozen Specification (Gate 2)

## 1. Scope & Principles
- **Offline-only, privacy-first**: zero cloud calls, zero telemetry, zero persistence unless the user explicitly exports.
- **Tauri v2 + Rust** monorepo. `localscribe-core` is the single source of truth for all domain types and pure logic.
- **No I/O in `localscribe-core`**: no `std::fs`, `std::net`, `tokio`, `sqlx`, `sled`, `rusqlite`, `tauri`, `whisper-rs`, `llama.cpp` bindings, etc.
- **Minimal deps**: `serde` + `serde_json` (dev-only), `schemars`, `thiserror`, `uuid` (v4 + serde), `chrono` (serde). No `tempfile`, no extra crates.

## 2. Canonical Types (localscribe-core)

### 2.1 Enums — **exact variants, exact casing**
```rust
pub enum Certainty { Explicit, Inferred, NeedsReview }
pub enum ActionItemStatus { Pending, NeedsReview }
pub enum MeetingStatus { Recorded, Transcribed, Summarized }
pub enum ModelTier { Tiny, Base, Small, Advanced }
```

### 2.2 Core Structs
```rust
pub struct MeetingId(pub Uuid);
pub struct SpeakerId(pub Uuid);

pub struct EvidenceSpan {
    pub segment_id: Uuid,
    pub start_ms: u64,
    pub end_ms: u64,
    pub text: String,          // verbatim slice from transcript
    pub confidence: f32,       // 0.0–1.0
}

pub struct Decision {
    pub id: Uuid,
    pub text: String,
    pub evidence: Vec<EvidenceSpan>,
    pub certainty: Certainty,
    pub speaker_id: Option<SpeakerId>,
    pub timestamp_ms: u64,
}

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

pub struct Topic {
    pub id: Uuid,
    pub name: String,
    pub summary: String,
    pub evidence: Vec<EvidenceSpan>,
    pub start_ms: u64,
    pub end_ms: u64,
    pub keywords: Vec<String>,
}

pub struct Speaker {
    pub id: SpeakerId,
    pub name: Option<String>,
    pub label: String,
    pub is_known: bool,
}

pub struct TranscriptSegment {
    pub id: Uuid,
    pub speaker_id: Option<SpeakerId>,
    pub start_ms: u64,
    pub end_ms: u64,
    pub text: String,
    pub confidence: f32,
    pub language: Option<String>,
    pub words: Vec<WordTimestamp>,
}

pub struct WordTimestamp {
    pub word: String,
    pub start_ms: u64,
    pub end_ms: u64,
    pub confidence: f32,
}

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
```

### 2.3 ExtractionOutput — **strict constraints**
```rust
pub struct ExtractionOutput {
    pub meeting_id: MeetingId,
    pub decisions: Vec<Decision>,        // max 50
    pub action_items: Vec<ActionItem>,   // max 50
    pub topics: Vec<Topic>,              // max 20
    pub summary: String,                 // ≤ 500 chars
    pub key_points: Vec<String>,         // ≤ 10 items, each ≤ 160 chars
    pub generated_at: DateTime<Utc>,
    pub model_used: String,
    pub processing_time_ms: u64,
}
```
**Validation rules** (must be enforced in code):
- `summary.len() ≤ 500`
- `key_points.len() ≤ 10`
- `∀ kp ∈ key_points: kp.len() ≤ 160`
- `decisions.len() ≤ 50`
- `action_items.len() ≤ 50`
- `topics.len() ≤ 20`
- Every `EvidenceSpan.text` must be a **verbatim substring** of the corresponding `TranscriptSegment.text` (case-sensitive, exact match).

### 2.4 Config — **removed from core**
`AppConfig`, `AudioConfig`, `VadConfig`, `LlmConfig`, `DatabaseConfig`, `UIPreferences`, `Theme`, `AccentColor`, `FontSize`, `PathConfig`, `PrivacyConfig`, `ModelConfig` → **do not exist in `localscribe-core`**. They live in the Tauri layer only.

### 2.5 Removed / Forbidden Types
- `ExtractionRequest`, `ExtractionSegment`, `ExtractionSpeaker` — **do not exist**
- `TranscriptionResult` — **does not exist**
- `ModelTier` variants: **only** `Tiny | Base | Small | Advanced`
- `MeetingStatus` variants: **only** `Recorded | Transcribed | Summarized`
- `ActionItemStatus` variants: **only** `Pending | NeedsReview`

## 3. Evidence Validation API
```rust
pub fn validate_evidence(
    spans: &[EvidenceSpan],
    segments: &[TranscriptSegment],
) -> Result<(), EvidenceError>;

#[derive(Debug, thiserror::Error)]
pub enum EvidenceError {
    #[error("span {span_id} references missing segment {segment_id}")]
    MissingSegment { span_id: Uuid, segment_id: Uuid },
    #[error("span {span_id} text not found verbatim in segment {segment_id}")]
    TextMismatch { span_id: Uuid, segment_id: Uuid },
    #[error("span {span_id} time range [{start_ms}, {end_ms}) outside segment [{seg_start}, {seg_end})")]
    TimeRangeMismatch { span_id: Uuid, segment_id: Uuid, start_ms: u64, end_ms: u64, seg_start: u64, seg_end: u64 },
}
```

## 4. Dependency Manifest (Cargo.toml — `localscribe-core`)
```toml
[dependencies]
serde = { version = "1.0", features = ["derive"] }
thiserror = "1.0"
schemars = { version = "1.0", features = ["uuid1", "chrono04"] }
uuid = { version = "1.0", features = ["v4", "serde"] }
chrono = { version = "0.4", features = ["serde"] }

[dev-dependencies]
serde_json = "1.0"
# tempfile REMOVED
```

## 5. Test Matrix — 19 Required Tests
All tests live in `crates/localscribe-core/tests/integration_tests.rs` (or `src/tests.rs` for unit tests).

| # | Test Name | Purpose |
|---|-----------|---------|
| 1 | `test_certainty_enum_values` | Only `Explicit`, `Inferred`, `NeedsReview` exist; serialize to lowercase |
| 2 | `test_action_item_status_enum_values` | Only `Pending`, `NeedsReview` exist |
| 3 | `test_meeting_status_enum_values` | Only `Recorded`, `Transcribed`, `Summarized` exist |
| 4 | `test_model_tier_enum_values` | Only `Tiny`, `Base`, `Small`, `Advanced` exist |
| 5 | `test_extraction_output_summary_max_500_chars` | Reject > 500 |
| 6 | `test_extraction_output_key_points_max_10_items` | Reject > 10 |
| 7 | `test_extraction_output_key_points_each_max_160_chars` | Reject item > 160 |
| 8 | `test_extraction_output_decisions_max_50` | Reject > 50 |
| 9 | `test_extraction_output_action_items_max_50` | Reject > 50 |
| 10 | `test_extraction_output_topics_max_20` | Reject > 20 |
| 11 | `test_evidence_span_verbatim_match_ok` | Exact substring passes |
| 12 | `test_evidence_span_verbatim_match_fail_case` | Case mismatch fails |
| 13 | `test_evidence_span_verbatim_match_fail_extra_word` | Extra word fails |
| 14 | `test_evidence_span_missing_segment` | Missing segment_id fails |
| 15 | `test_evidence_span_time_range_mismatch` | Span outside segment fails |
| 16 | `test_no_unauthorized_types_in_core` | `ExtractionRequest`, `ExtractionSegment`, `ExtractionSpeaker`, `TranscriptionResult`, `AppConfig`, `AudioConfig`, `VadConfig`, `LlmConfig`, `DatabaseConfig`, `UIPreferences`, `Theme`, `AccentColor`, `FontSize`, `PathConfig`, `PrivacyConfig`, `ModelConfig` do not compile |
| 17 | `test_no_forbidden_deps_in_cargo_toml` | `tempfile`, `sqlx`, `sled`, `rusqlite`, `tauri`, `whisper-rs`, `llama-cpp-2`, `tokio`, `reqwest`, `surf`, `isahc` absent |
| 18 | `test_core_compiles_without_std_fs_net` | No `std::fs`, `std::net`, `tokio::fs`, `tokio::net` in core |
| 19 | `test_schema_generation_all_types` | `schemars::schema_for!` works for every exported type |

## 6. Verification Commands (must pass)
```bash
# From repo root
cargo fmt --all -- --check
cargo check -p localscribe-core
cargo test -p localscribe-core
cargo build -p localscribe-core --release
cd app && npm run build
```

## 7. Git Safety
- Work on a feature branch `gate2-remediation`
- No commits to `main` until all verification commands pass
- Final report must include `git diff --stat` and list of deleted/modified/added files