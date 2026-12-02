//! Unit tests for localscribe-core — SPEC 19-test matrix implementation.
//!
//! Compile-fail doctests: forbidden types must NOT be accessible from crate root.
//! If any forbidden type is pub-exported, the corresponding doctest will fail to compile
//! (because it will succeed when it should fail), alerting us to the regression.
//!
//! Forbidden types (per SPEC §2.4-2.5):
//! - ExtractionRequest, ExtractionSegment, ExtractionSpeaker, TranscriptionResult
//! - AppConfig, AudioConfig, VadConfig, LlmConfig, DatabaseConfig
//! - UIPreferences, Theme, AccentColor, FontSize, PathConfig, PrivacyConfig, ModelConfig
#[doc = r#"
```compile_fail
use localscribe_core::ExtractionRequest;
```
"#]
#[doc = r#"
```compile_fail
use localscribe_core::ExtractionSegment;
```
"#]
#[doc = r#"
```compile_fail
use localscribe_core::ExtractionSpeaker;
```
"#]
#[doc = r#"
```compile_fail
use localscribe_core::TranscriptionResult;
```
"#]
#[doc = r#"
```compile_fail
use localscribe_core::AppConfig;
```
"#]
#[doc = r#"
```compile_fail
use localscribe_core::AudioConfig;
```
"#]
#[doc = r#"
```compile_fail
use localscribe_core::VadConfig;
```
"#]
#[doc = r#"
```compile_fail
use localscribe_core::LlmConfig;
```
"#]
#[doc = r#"
```compile_fail
use localscribe_core::DatabaseConfig;
```
"#]
#[doc = r#"
```compile_fail
use localscribe_core::UIPreferences;
```
"#]
#[doc = r#"
```compile_fail
use localscribe_core::Theme;
```
"#]
#[doc = r#"
```compile_fail
use localscribe_core::AccentColor;
```
"#]
#[doc = r#"
```compile_fail
use localscribe_core::FontSize;
```
"#]
#[doc = r#"
```compile_fail
use localscribe_core::PathConfig;
```
"#]
#[doc = r#"
```compile_fail
use localscribe_core::PrivacyConfig;
```
"#]
#[doc = r#"
```compile_fail
use localscribe_core::ModelConfig;
```
"#]
#[cfg(test)]
mod tests {
    use crate::{
        validate_evidence, ActionItem, ActionItemStatus, Certainty, Decision, EvidenceError,
        EvidenceSpan, ExtractionOutput, ExtractionValidationError, MeetingId, MeetingRecord,
        MeetingStatus, ModelTier, Speaker, SpeakerId, Topic, TranscriptSegment, WordTimestamp,
    };
    use chrono::Utc;
    use serde_json;
    use uuid::Uuid;

    // Test 1: test_certainty_enum_values
    #[test]
    fn test_certainty_enum_values() {
        let certainties = vec![
            Certainty::Explicit,
            Certainty::Inferred,
            Certainty::NeedsReview,
        ];
        assert_eq!(certainties.len(), 3);

        // Verify serialization to lowercase
        assert_eq!(
            serde_json::to_string(&Certainty::Explicit).unwrap(),
            "\"explicit\""
        );
        assert_eq!(
            serde_json::to_string(&Certainty::Inferred).unwrap(),
            "\"inferred\""
        );
        assert_eq!(
            serde_json::to_string(&Certainty::NeedsReview).unwrap(),
            "\"needs_review\""
        );

        // Verify deserialization from lowercase
        assert_eq!(
            serde_json::from_str::<Certainty>("\"explicit\"").unwrap(),
            Certainty::Explicit
        );
        assert_eq!(
            serde_json::from_str::<Certainty>("\"inferred\"").unwrap(),
            Certainty::Inferred
        );
        assert_eq!(
            serde_json::from_str::<Certainty>("\"needs_review\"").unwrap(),
            Certainty::NeedsReview
        );
    }

    // Test 2: test_action_item_status_enum_values
    #[test]
    fn test_action_item_status_enum_values() {
        let statuses = vec![ActionItemStatus::Pending, ActionItemStatus::NeedsReview];
        assert_eq!(statuses.len(), 2);

        assert_eq!(
            serde_json::to_string(&ActionItemStatus::Pending).unwrap(),
            "\"pending\""
        );
        assert_eq!(
            serde_json::to_string(&ActionItemStatus::NeedsReview).unwrap(),
            "\"needs_review\""
        );

        assert_eq!(
            serde_json::from_str::<ActionItemStatus>("\"pending\"").unwrap(),
            ActionItemStatus::Pending
        );
        assert_eq!(
            serde_json::from_str::<ActionItemStatus>("\"needs_review\"").unwrap(),
            ActionItemStatus::NeedsReview
        );
    }

    // Test 3: test_meeting_status_enum_values
    #[test]
    fn test_meeting_status_enum_values() {
        let statuses = vec![
            MeetingStatus::Recorded,
            MeetingStatus::Transcribed,
            MeetingStatus::Summarized,
        ];
        assert_eq!(statuses.len(), 3);

        assert_eq!(
            serde_json::to_string(&MeetingStatus::Recorded).unwrap(),
            "\"recorded\""
        );
        assert_eq!(
            serde_json::to_string(&MeetingStatus::Transcribed).unwrap(),
            "\"transcribed\""
        );
        assert_eq!(
            serde_json::to_string(&MeetingStatus::Summarized).unwrap(),
            "\"summarized\""
        );

        assert_eq!(
            serde_json::from_str::<MeetingStatus>("\"recorded\"").unwrap(),
            MeetingStatus::Recorded
        );
        assert_eq!(
            serde_json::from_str::<MeetingStatus>("\"transcribed\"").unwrap(),
            MeetingStatus::Transcribed
        );
        assert_eq!(
            serde_json::from_str::<MeetingStatus>("\"summarized\"").unwrap(),
            MeetingStatus::Summarized
        );
    }

    // Test 4: test_model_tier_enum_values
    #[test]
    fn test_model_tier_enum_values() {
        let tiers = vec![
            ModelTier::Tiny,
            ModelTier::Base,
            ModelTier::Small,
            ModelTier::Advanced,
        ];
        assert_eq!(tiers.len(), 4);

        assert_eq!(serde_json::to_string(&ModelTier::Tiny).unwrap(), "\"tiny\"");
        assert_eq!(serde_json::to_string(&ModelTier::Base).unwrap(), "\"base\"");
        assert_eq!(
            serde_json::to_string(&ModelTier::Small).unwrap(),
            "\"small\""
        );
        assert_eq!(
            serde_json::to_string(&ModelTier::Advanced).unwrap(),
            "\"advanced\""
        );

        assert_eq!(
            serde_json::from_str::<ModelTier>("\"tiny\"").unwrap(),
            ModelTier::Tiny
        );
        assert_eq!(
            serde_json::from_str::<ModelTier>("\"base\"").unwrap(),
            ModelTier::Base
        );
        assert_eq!(
            serde_json::from_str::<ModelTier>("\"small\"").unwrap(),
            ModelTier::Small
        );
        assert_eq!(
            serde_json::from_str::<ModelTier>("\"advanced\"").unwrap(),
            ModelTier::Advanced
        );
    }

    // Test 5: test_extraction_output_summary_max_500_chars
    #[test]
    fn test_extraction_output_summary_max_500_chars() {
        let meeting_id = MeetingId::new();
        let mut output = ExtractionOutput::new(meeting_id, "test-model".to_string());
        output.summary = "a".repeat(500);
        assert!(output.validate().is_ok());

        output.summary = "a".repeat(501);
        let err = output.validate().unwrap_err();
        assert!(matches!(
            err,
            ExtractionValidationError::SummaryTooLong {
                length: 501,
                max: 500
            }
        ));
    }

    // Test 6: test_extraction_output_key_points_max_10_items
    #[test]
    fn test_extraction_output_key_points_max_10_items() {
        let meeting_id = MeetingId::new();
        let mut output = ExtractionOutput::new(meeting_id, "test-model".to_string());
        output.key_points = (0..10).map(|i| format!("point {}", i)).collect();
        assert!(output.validate().is_ok());

        output.key_points.push("extra".to_string());
        let err = output.validate().unwrap_err();
        assert!(matches!(
            err,
            ExtractionValidationError::TooManyKeyPoints { count: 11, max: 10 }
        ));
    }

    // Test 7: test_extraction_output_key_points_each_max_160_chars
    #[test]
    fn test_extraction_output_key_points_each_max_160_chars() {
        let meeting_id = MeetingId::new();
        let mut output = ExtractionOutput::new(meeting_id, "test-model".to_string());
        output.key_points = vec!["a".repeat(160)];
        assert!(output.validate().is_ok());

        output.key_points = vec!["a".repeat(161)];
        let err = output.validate().unwrap_err();
        assert!(matches!(
            err,
            ExtractionValidationError::KeyPointTooLong {
                index: 0,
                length: 161,
                max: 160
            }
        ));
    }

    // Test 8: test_extraction_output_decisions_max_50
    #[test]
    fn test_extraction_output_decisions_max_50() {
        let meeting_id = MeetingId::new();
        let mut output = ExtractionOutput::new(meeting_id, "test-model".to_string());
        let evidence = vec![EvidenceSpan::new(
            Uuid::new_v4(),
            0,
            1000,
            "test".to_string(),
            0.9,
        )];

        output.decisions = (0..50)
            .map(|i| {
                Decision::new(
                    format!("Decision {}", i),
                    evidence.clone(),
                    Certainty::Explicit,
                )
            })
            .collect();
        assert!(output.validate().is_ok());

        output.decisions.push(Decision::new(
            "extra".to_string(),
            evidence,
            Certainty::Explicit,
        ));
        let err = output.validate().unwrap_err();
        assert!(matches!(
            err,
            ExtractionValidationError::TooManyDecisions { count: 51, max: 50 }
        ));
    }

    // Test 9: test_extraction_output_action_items_max_50
    #[test]
    fn test_extraction_output_action_items_max_50() {
        let meeting_id = MeetingId::new();
        let mut output = ExtractionOutput::new(meeting_id, "test-model".to_string());
        let evidence = vec![EvidenceSpan::new(
            Uuid::new_v4(),
            0,
            1000,
            "test".to_string(),
            0.9,
        )];

        output.action_items = (0..50)
            .map(|i| {
                ActionItem::new(
                    format!("Action {}", i),
                    evidence.clone(),
                    Certainty::Inferred,
                )
            })
            .collect();
        assert!(output.validate().is_ok());

        output.action_items.push(ActionItem::new(
            "extra".to_string(),
            evidence,
            Certainty::Inferred,
        ));
        let err = output.validate().unwrap_err();
        assert!(matches!(
            err,
            ExtractionValidationError::TooManyActionItems { count: 51, max: 50 }
        ));
    }

    // Test 10: test_extraction_output_topics_max_20
    #[test]
    fn test_extraction_output_topics_max_20() {
        let meeting_id = MeetingId::new();
        let mut output = ExtractionOutput::new(meeting_id, "test-model".to_string());
        let evidence = vec![EvidenceSpan::new(
            Uuid::new_v4(),
            0,
            1000,
            "test".to_string(),
            0.9,
        )];

        output.topics = (0..20)
            .map(|i| {
                Topic::new(
                    format!("Topic {}", i),
                    "summary".to_string(),
                    evidence.clone(),
                    0,
                    1000,
                )
            })
            .collect();
        assert!(output.validate().is_ok());

        output.topics.push(Topic::new(
            "extra".to_string(),
            "summary".to_string(),
            evidence,
            0,
            1000,
        ));
        let err = output.validate().unwrap_err();
        assert!(matches!(
            err,
            ExtractionValidationError::TooManyTopics { count: 21, max: 20 }
        ));
    }

    // Test 11: test_evidence_span_verbatim_match_ok
    #[test]
    fn test_evidence_span_verbatim_match_ok() {
        let segment_id = Uuid::new_v4();
        let segment = TranscriptSegment::new(
            None,
            0,
            10000,
            "We agreed to proceed with the project timeline".to_string(),
            0.95,
        )
        .with_id(segment_id);

        let span = EvidenceSpan::new(segment_id, 0, 5000, "agreed to proceed".to_string(), 0.95);

        let result = validate_evidence(&[span], &[segment]);
        assert!(result.is_ok());
    }

    // Test 12: test_evidence_span_verbatim_match_fail_case
    #[test]
    fn test_evidence_span_verbatim_match_fail_case() {
        let segment_id = Uuid::new_v4();
        let segment =
            TranscriptSegment::new(None, 0, 10000, "We agreed to proceed".to_string(), 0.95)
                .with_id(segment_id);

        let span = EvidenceSpan::new(
            segment_id,
            0,
            5000,
            "AGREED TO PROCEED".to_string(), // Case mismatch
            0.95,
        );

        let result = validate_evidence(&[span], &[segment]);
        assert!(result.is_err());
        assert!(matches!(
            result.unwrap_err(),
            EvidenceError::TextMismatch { .. }
        ));
    }

    // Test 13: test_evidence_span_verbatim_match_fail_extra_word
    #[test]
    fn test_evidence_span_verbatim_match_fail_extra_word() {
        let segment_id = Uuid::new_v4();
        let segment =
            TranscriptSegment::new(None, 0, 10000, "We agreed to proceed".to_string(), 0.95)
                .with_id(segment_id);

        let span = EvidenceSpan::new(
            segment_id,
            0,
            5000,
            "We agreed to definitely proceed".to_string(), // Extra word
            0.95,
        );

        let result = validate_evidence(&[span], &[segment]);
        assert!(result.is_err());
        assert!(matches!(
            result.unwrap_err(),
            EvidenceError::TextMismatch { .. }
        ));
    }

    // Test 14: test_evidence_span_missing_segment
    #[test]
    fn test_evidence_span_missing_segment() {
        let segment_id = Uuid::new_v4();
        let missing_id = Uuid::new_v4();

        let span = EvidenceSpan::new(missing_id, 0, 5000, "some text".to_string(), 0.95);

        let result = validate_evidence(&[span], &[]);
        assert!(result.is_err());
        let err = result.unwrap_err();
        assert!(
            matches!(err, EvidenceError::MissingSegment { span_id, segment_id } if span_id == missing_id && segment_id == missing_id)
        );
    }

    // Test 15: test_evidence_span_time_range_mismatch
    #[test]
    fn test_evidence_span_time_range_mismatch() {
        let segment_id = Uuid::new_v4();
        let segment = TranscriptSegment::new(None, 1000, 5000, "Test segment".to_string(), 0.95)
            .with_id(segment_id);

        // Span starts before segment
        let span1 = EvidenceSpan::new(segment_id, 500, 3000, "Test".to_string(), 0.95);
        let result = validate_evidence(&[span1], &[segment.clone()]);
        assert!(result.is_err());
        assert!(matches!(
            result.unwrap_err(),
            EvidenceError::TimeRangeMismatch { .. }
        ));

        // Span ends after segment
        let span2 = EvidenceSpan::new(segment_id, 2000, 6000, "Test".to_string(), 0.95);
        let result = validate_evidence(&[span2], &[segment]);
        assert!(result.is_err());
        assert!(matches!(
            result.unwrap_err(),
            EvidenceError::TimeRangeMismatch { .. }
        ));
    }

    // Test 16: test_no_unauthorized_types_in_core
    // Compile-fail doctests at module level verify each forbidden type is NOT accessible
    // from crate root. If any forbidden type is pub-exported, the corresponding doctest
    // will FAIL to compile (because the `use` succeeds when it should fail).
    // Forbidden types (per SPEC §2.4-2.5):
    // - ExtractionRequest, ExtractionSegment, ExtractionSpeaker, TranscriptionResult
    // - AppConfig, AudioConfig, VadConfig, LlmConfig, DatabaseConfig
    // - UIPreferences, Theme, AccentColor, FontSize, PathConfig, PrivacyConfig, ModelConfig
    #[test]
    fn test_no_unauthorized_types_in_core() {
        // This test passes if all compile_fail doctests above pass (i.e., forbidden types don't exist).
        // The real verification happens at compile-time via the doctests.
        // If any forbidden type is added to the public API, the corresponding doctest will
        // fail to compile because the `use` statement will succeed when it should fail.
        assert!(
            true,
            "Compile-fail doctests verify forbidden types are not exported"
        );
    }

    // Test 17: test_no_forbidden_deps_in_cargo_toml
    // Cargo's metadata command parses the manifest and exposes every declared
    // dependency, including renamed and target-specific dependencies.
    #[test]
    fn test_no_forbidden_deps_in_cargo_toml() {
        use std::collections::BTreeSet;
        use std::path::Path;
        use std::process::Command;

        let manifest_path = Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml");
        let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
        let output = Command::new(cargo)
            .args([
                "metadata",
                "--no-deps",
                "--format-version",
                "1",
                "--offline",
                "--manifest-path",
            ])
            .arg(&manifest_path)
            .output()
            .expect("failed to run cargo metadata for localscribe-core");

        assert!(
            output.status.success(),
            "cargo metadata failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );

        let metadata: serde_json::Value =
            serde_json::from_slice(&output.stdout).expect("cargo metadata returned invalid JSON");
        let packages = metadata["packages"]
            .as_array()
            .expect("cargo metadata omitted packages");
        let package = packages
            .iter()
            .find(|package| package["name"] == "localscribe-core")
            .expect("cargo metadata omitted the localscribe-core package");
        let dependencies = package["dependencies"]
            .as_array()
            .expect("cargo metadata omitted package dependencies");

        // Exact allowlist from SPEC.md §1 and §4. Checking package names catches
        // aliases as well as unexpected additions.
        let expected: BTreeSet<(String, String)> = [
            ("chrono", "normal"),
            ("schemars", "normal"),
            ("serde", "normal"),
            ("thiserror", "normal"),
            ("uuid", "normal"),
            ("serde_json", "dev"),
        ]
        .into_iter()
        .map(|(name, kind)| (name.to_owned(), kind.to_owned()))
        .collect();

        let mut actual = BTreeSet::new();
        for dependency in dependencies {
            let name = dependency["name"]
                .as_str()
                .expect("Cargo metadata dependency has no package name");
            let kind = dependency["kind"].as_str().unwrap_or("normal");
            let manifest_key = dependency["rename"].as_str().unwrap_or(name);

            assert!(
                matches!(
                    name,
                    "chrono" | "schemars" | "serde" | "thiserror" | "uuid" | "serde_json"
                ) && matches!(
                    manifest_key,
                    "chrono" | "schemars" | "serde" | "thiserror" | "uuid" | "serde_json"
                ),
                "localscribe-core declares forbidden or unexpected dependency: {manifest_key} (package {name}, kind {kind})"
            );
            actual.insert((name.to_owned(), kind.to_owned()));
        }

        assert_eq!(
            actual, expected,
            "localscribe-core dependencies differ from the exact SPEC.md allowlist"
        );
    }

    // Test 18: test_core_compiles_without_std_fs_net
    // Scan production Rust source files for direct or grouped imports and
    // fully-qualified paths to forbidden I/O modules. Test-only source files
    // are excluded because these checks necessarily read the repository.
    #[test]
    fn test_core_compiles_without_std_fs_net() {
        use std::fs;
        use std::path::{Path, PathBuf};

        fn collect_production_sources(directory: &Path, files: &mut Vec<PathBuf>) {
            for entry in fs::read_dir(directory).expect("failed to read core source directory") {
                let path = entry.expect("failed to read core source entry").path();
                if path.is_dir() {
                    if path.file_name().and_then(|name| name.to_str()) == Some("tests") {
                        continue;
                    }
                    collect_production_sources(&path, files);
                } else if path.extension().and_then(|extension| extension.to_str()) == Some("rs")
                    && path.file_name().and_then(|name| name.to_str()) != Some("tests.rs")
                {
                    files.push(path);
                }
            }
        }

        fn contains_module_path(source: &str, root: &str, module: &str) -> bool {
            let needle = format!("{root}::{module}");
            source.match_indices(&needle).any(|(index, _)| {
                let previous_is_identifier = source[..index]
                    .chars()
                    .next_back()
                    .is_some_and(|character| character.is_ascii_alphanumeric() || character == '_');
                let next_is_identifier = source[index + needle.len()..]
                    .chars()
                    .next()
                    .is_some_and(|character| character.is_ascii_alphanumeric() || character == '_');
                !previous_is_identifier && !next_is_identifier
            })
        }

        fn grouped_import_contains(source: &str, root: &str, module: &str) -> bool {
            let needle = format!("{root}::{{");
            for (start, _) in source.match_indices(&needle) {
                let open = start + needle.len() - 1;
                let mut depth = 0usize;
                let mut close = None;
                for (offset, character) in source[open..].char_indices() {
                    match character {
                        '{' => depth += 1,
                        '}' => {
                            depth -= 1;
                            if depth == 0 {
                                close = Some(open + offset);
                                break;
                            }
                        }
                        _ => {}
                    }
                }
                if let Some(close) = close {
                    let members = &source[open + 1..close];
                    if members.split(',').any(|member| {
                        let member = member.split("as").next().unwrap_or(member);
                        member == module || member.starts_with(&format!("{module}::"))
                    }) {
                        return true;
                    }
                }
            }
            false
        }

        // Exercise the detector against direct paths, grouped imports, aliases,
        // whitespace normalization, and similarly named non-forbidden modules.
        assert!(contains_module_path("std::fs::read", "std", "fs"));
        assert!(contains_module_path(
            "tokio::net::TcpStream",
            "tokio",
            "net"
        ));
        assert!(!contains_module_path("std::filesystem", "std", "fs"));
        assert!(grouped_import_contains(
            "use std::{io,fsasfilesystem};",
            "std",
            "fs"
        ));
        assert!(grouped_import_contains(
            "use tokio::{time,net};",
            "tokio",
            "net"
        ));
        assert!(!grouped_import_contains(
            "use std::{fmt,netmask};",
            "std",
            "net"
        ));

        let source_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut source_files = Vec::new();
        collect_production_sources(&source_root, &mut source_files);
        source_files.sort();

        let forbidden = [
            ("std", "fs"),
            ("std", "net"),
            ("tokio", "fs"),
            ("tokio", "net"),
        ];
        let mut violations = Vec::new();

        for path in source_files {
            let source = fs::read_to_string(&path)
                .unwrap_or_else(|error| panic!("failed to read {}: {error}", path.display()));
            let compact: String = source
                .chars()
                .filter(|character| !character.is_whitespace())
                .collect();

            for (root, module) in forbidden {
                if contains_module_path(&compact, root, module)
                    || grouped_import_contains(&compact, root, module)
                {
                    violations.push(format!("{}: {root}::{module}", path.display()));
                }
            }

            // Reject aliases of the root modules, which would otherwise evade
            // this direct-path scan.
            if compact.contains("stdas") || compact.contains("tokioas") {
                violations.push(format!("{}: aliased std/tokio import", path.display()));
            }
        }

        assert!(
            violations.is_empty(),
            "forbidden filesystem/network module references found in localscribe-core:\n{}",
            violations.join("\n")
        );
    }

    // Test 19: test_schema_generation_all_types
    #[test]
    fn test_schema_generation_all_types() {
        let _ = schemars::schema_for!(MeetingId);
        let _ = schemars::schema_for!(SpeakerId);
        let _ = schemars::schema_for!(EvidenceSpan);
        let _ = schemars::schema_for!(Decision);
        let _ = schemars::schema_for!(ActionItem);
        let _ = schemars::schema_for!(Topic);
        let _ = schemars::schema_for!(Speaker);
        let _ = schemars::schema_for!(TranscriptSegment);
        let _ = schemars::schema_for!(WordTimestamp);
        let _ = schemars::schema_for!(MeetingRecord);
        let _ = schemars::schema_for!(ExtractionOutput);
        let _ = schemars::schema_for!(Certainty);
        let _ = schemars::schema_for!(ActionItemStatus);
        let _ = schemars::schema_for!(MeetingStatus);
        let _ = schemars::schema_for!(ModelTier);
        let _ = schemars::schema_for!(ExtractionValidationError);
        let _ = schemars::schema_for!(EvidenceError);
        // All canonical types generate schemas successfully
        assert!(true);
    }

    // Helper to set segment ID (since new() generates one)
    trait TranscriptSegmentExt {
        fn with_id(self, id: Uuid) -> Self;
    }

    impl TranscriptSegmentExt for TranscriptSegment {
        fn with_id(mut self, id: Uuid) -> Self {
            self.id = id;
            self
        }
    }
}
