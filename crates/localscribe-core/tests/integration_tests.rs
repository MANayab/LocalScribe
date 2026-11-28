//! Integration tests for localscribe-core — SPEC compliance verification.

use chrono::Utc;
use localscribe_core::{
    validate_evidence, ActionItem, ActionItemStatus, Certainty, Decision, EvidenceError,
    EvidenceSpan, ExtractionOutput, ExtractionValidationError, MeetingId, MeetingRecord,
    MeetingStatus, ModelTier, Speaker, SpeakerId, Topic, TranscriptSegment, WordTimestamp,
};
use uuid::Uuid;

#[test]
fn test_full_meeting_workflow() {
    // Create a new meeting
    let mut meeting = MeetingRecord::new("Project Kickoff".to_string());

    // Add speakers
    let speaker1 = Speaker::new("Speaker 1".to_string()).with_name("Alice".to_string());
    let speaker2 = Speaker::new("Speaker 2".to_string()).with_name("Bob".to_string());
    let speaker1_id = speaker1.id;
    let speaker2_id = speaker2.id;
    meeting.add_speaker(speaker1);
    meeting.add_speaker(speaker2);

    // Add transcript segments
    let segment1 = TranscriptSegment::new(
        Some(speaker1_id),
        0,
        5000,
        "Welcome everyone to the project kickoff meeting".to_string(),
        0.98,
    )
    .with_language("en".to_string());

    let segment2 = TranscriptSegment::new(
        Some(speaker2_id),
        5000,
        12000,
        "Thanks Alice. I think we should decide on the timeline first".to_string(),
        0.95,
    )
    .with_language("en".to_string());

    let segment3 = TranscriptSegment::new(
        Some(speaker1_id),
        12000,
        20000,
        "Agreed. Let's set a 6-week timeline with milestones every 2 weeks".to_string(),
        0.97,
    )
    .with_language("en".to_string());

    meeting.add_segment(segment1);
    meeting.add_segment(segment2);
    meeting.add_segment(segment3);

    // Add a decision with evidence
    let decision_evidence = vec![EvidenceSpan::new(
        meeting.segments[2].id,
        12000,
        20000,
        "Let's set a 6-week timeline with milestones every 2 weeks".to_string(),
        0.97,
    )];
    let decision = Decision::new(
        "Set 6-week project timeline with bi-weekly milestones".to_string(),
        decision_evidence,
        Certainty::Explicit,
    )
    .with_speaker(speaker1_id)
    .with_timestamp(12000);
    meeting.add_decision(decision);

    // Add action items
    let action_evidence = vec![EvidenceSpan::new(
        meeting.segments[1].id,
        5000,
        12000,
        "I think we should decide on the timeline first".to_string(),
        0.95,
    )];
    let action_item = ActionItem::new(
        "Create detailed project plan with milestones".to_string(),
        action_evidence,
        Certainty::Inferred,
    )
    .with_assignee("Alice".to_string())
    .with_due_date(Utc::now() + chrono::Duration::days(7))
    .with_speaker(speaker2_id)
    .with_timestamp(5000);
    meeting.add_action_item(action_item);

    // Add topic
    let topic_evidence = vec![
        EvidenceSpan::new(
            meeting.segments[0].id,
            0,
            5000,
            "Welcome everyone to the project kickoff meeting".to_string(),
            0.98,
        ),
        EvidenceSpan::new(
            meeting.segments[1].id,
            5000,
            12000,
            "Thanks Alice. I think we should decide on the timeline first".to_string(),
            0.95,
        ),
        EvidenceSpan::new(
            meeting.segments[2].id,
            12000,
            20000,
            "Agreed. Let's set a 6-week timeline with milestones every 2 weeks".to_string(),
            0.97,
        ),
    ];
    let topic = Topic::new(
        "Project Timeline".to_string(),
        "Discussed and agreed on a 6-week timeline with bi-weekly milestones".to_string(),
        topic_evidence,
        0,
        20000,
    )
    .with_keywords(vec![
        "timeline".to_string(),
        "milestones".to_string(),
        "planning".to_string(),
    ]);
    meeting.add_topic(topic);

    // Set meeting as completed
    let start = Utc::now() - chrono::Duration::minutes(30);
    let end = Utc::now();
    meeting.set_started(start);
    meeting.set_ended(end);
    meeting.set_status(MeetingStatus::Summarized);
    meeting.set_summary("Project kickoff meeting. Agreed on 6-week timeline with bi-weekly milestones. Alice to create detailed project plan.".to_string());

    // Verify meeting state
    assert_eq!(meeting.title, "Project Kickoff");
    assert_eq!(meeting.status, MeetingStatus::Summarized);
    assert_eq!(meeting.speakers.len(), 2);
    assert_eq!(meeting.segments.len(), 3);
    assert_eq!(meeting.decisions.len(), 1);
    assert_eq!(meeting.action_items.len(), 1);
    assert_eq!(meeting.topics.len(), 1);
    assert!(meeting.summary.is_some());
    assert_eq!(meeting.duration_ms, 30 * 60 * 1000);

    // Verify serialization round-trip
    let json = serde_json::to_string(&meeting).unwrap();
    let deserialized: MeetingRecord = serde_json::from_str(&json).unwrap();
    assert_eq!(meeting.id, deserialized.id);
    assert_eq!(meeting.title, deserialized.title);
    assert_eq!(meeting.decisions.len(), deserialized.decisions.len());
    assert_eq!(meeting.action_items.len(), deserialized.action_items.len());
    assert_eq!(meeting.topics.len(), deserialized.topics.len());
}

#[test]
fn test_evidence_span_partial_eq() {
    let segment_id = Uuid::new_v4();
    let span1 = EvidenceSpan::new(segment_id, 1000, 2000, "Test".to_string(), 0.9);
    let span2 = EvidenceSpan::new(segment_id, 1000, 2000, "Test".to_string(), 0.9);
    let span3 = EvidenceSpan::new(segment_id, 1000, 3000, "Test".to_string(), 0.9);

    assert_eq!(span1, span2);
    assert_ne!(span1, span3);
}

#[test]
fn test_decision_partial_eq() {
    let evidence = vec![EvidenceSpan::new(
        Uuid::new_v4(),
        0,
        1000,
        "Test".to_string(),
        0.9,
    )];
    let decision1 = Decision::new("Test".to_string(), evidence.clone(), Certainty::Explicit);
    let decision2 = Decision::new("Test".to_string(), evidence.clone(), Certainty::Explicit);
    let decision3 = Decision::new("Different".to_string(), evidence, Certainty::Explicit);

    // Different IDs should make them not equal
    assert_ne!(decision1, decision2);
    assert_ne!(decision1, decision3);
}

#[test]
fn test_action_item_partial_eq() {
    let evidence = vec![EvidenceSpan::new(
        Uuid::new_v4(),
        0,
        1000,
        "Test".to_string(),
        0.9,
    )];
    let item1 = ActionItem::new("Test".to_string(), evidence.clone(), Certainty::Explicit);
    let item2 = ActionItem::new("Test".to_string(), evidence.clone(), Certainty::Explicit);
    let item3 = ActionItem::new("Different".to_string(), evidence, Certainty::Explicit);

    assert_ne!(item1, item2);
    assert_ne!(item1, item3);
}

#[test]
fn test_topic_partial_eq() {
    let evidence = vec![EvidenceSpan::new(
        Uuid::new_v4(),
        0,
        1000,
        "Test".to_string(),
        0.9,
    )];
    let topic1 = Topic::new(
        "Test".to_string(),
        "Summary".to_string(),
        evidence.clone(),
        0,
        1000,
    );
    let topic2 = Topic::new(
        "Test".to_string(),
        "Summary".to_string(),
        evidence.clone(),
        0,
        1000,
    );
    let topic3 = Topic::new(
        "Different".to_string(),
        "Summary".to_string(),
        evidence,
        0,
        1000,
    );

    assert_ne!(topic1, topic2);
    assert_ne!(topic1, topic3);
}

#[test]
fn test_transcript_segment_partial_eq() {
    let segment1 = TranscriptSegment::new(None, 0, 1000, "Test".to_string(), 0.9);
    let segment2 = TranscriptSegment::new(None, 0, 1000, "Test".to_string(), 0.9);
    let segment3 = TranscriptSegment::new(None, 0, 2000, "Test".to_string(), 0.9);

    assert_ne!(segment1, segment2);
    assert_ne!(segment1, segment3);
}

#[test]
fn test_meeting_record_partial_eq() {
    let meeting1 = MeetingRecord::new("Test".to_string());
    let meeting2 = MeetingRecord::new("Test".to_string());

    assert_ne!(meeting1, meeting2); // Different IDs
}

#[test]
fn test_speaker_partial_eq() {
    let speaker1 = Speaker::new("Speaker 1".to_string());
    let speaker2 = Speaker::new("Speaker 1".to_string());

    assert_ne!(speaker1, speaker2); // Different IDs
}

#[test]
fn test_model_tier_serialization() {
    let tiers = vec![
        ModelTier::Tiny,
        ModelTier::Base,
        ModelTier::Small,
        ModelTier::Advanced,
    ];

    for tier in tiers {
        let json = serde_json::to_string(&tier).unwrap();
        let deserialized: ModelTier = serde_json::from_str(&json).unwrap();
        assert_eq!(tier, deserialized);
    }
}

#[test]
fn test_certainty_serialization() {
    let certainties = vec![
        Certainty::Explicit,
        Certainty::Inferred,
        Certainty::NeedsReview,
    ];

    for cert in certainties {
        let json = serde_json::to_string(&cert).unwrap();
        let deserialized: Certainty = serde_json::from_str(&json).unwrap();
        assert_eq!(cert, deserialized);
    }
}

#[test]
fn test_meeting_status_serialization() {
    let statuses = vec![
        MeetingStatus::Recorded,
        MeetingStatus::Transcribed,
        MeetingStatus::Summarized,
    ];

    for status in statuses {
        let json = serde_json::to_string(&status).unwrap();
        let deserialized: MeetingStatus = serde_json::from_str(&json).unwrap();
        assert_eq!(status, deserialized);
    }
}

#[test]
fn test_action_item_status_serialization() {
    let statuses = vec![ActionItemStatus::Pending, ActionItemStatus::NeedsReview];

    for status in statuses {
        let json = serde_json::to_string(&status).unwrap();
        let deserialized: ActionItemStatus = serde_json::from_str(&json).unwrap();
        assert_eq!(status, deserialized);
    }
}

#[test]
fn test_meeting_record_serialization() {
    let meeting = MeetingRecord::new("Test Meeting".to_string());
    let json = serde_json::to_string(&meeting).unwrap();
    let deserialized: MeetingRecord = serde_json::from_str(&json).unwrap();
    assert_eq!(meeting.title, deserialized.title);
    assert_eq!(meeting.id, deserialized.id);
}

#[test]
fn test_decision_serialization() {
    let decision = Decision::new("Test".to_string(), vec![], Certainty::Explicit);
    let json = serde_json::to_string(&decision).unwrap();
    let deserialized: Decision = serde_json::from_str(&json).unwrap();
    assert_eq!(decision.text, deserialized.text);
    assert_eq!(decision.id, deserialized.id);
}

#[test]
fn test_action_item_serialization() {
    let item = ActionItem::new("Test".to_string(), vec![], Certainty::Inferred);
    let json = serde_json::to_string(&item).unwrap();
    let deserialized: ActionItem = serde_json::from_str(&json).unwrap();
    assert_eq!(item.text, deserialized.text);
    assert_eq!(item.id, deserialized.id);
}

#[test]
fn test_topic_serialization() {
    let topic = Topic::new("Test".to_string(), "Summary".to_string(), vec![], 0, 1000);
    let json = serde_json::to_string(&topic).unwrap();
    let deserialized: Topic = serde_json::from_str(&json).unwrap();
    assert_eq!(topic.name, deserialized.name);
    assert_eq!(topic.id, deserialized.id);
}

#[test]
fn test_transcript_segment_serialization() {
    let segment = TranscriptSegment::new(None, 0, 1000, "Hello".to_string(), 0.9);
    let json = serde_json::to_string(&segment).unwrap();
    let deserialized: TranscriptSegment = serde_json::from_str(&json).unwrap();
    assert_eq!(segment.text, deserialized.text);
    assert_eq!(segment.id, deserialized.id);
}

#[test]
fn test_evidence_span_serialization() {
    let span = EvidenceSpan::new(Uuid::new_v4(), 1000, 2000, "Test".to_string(), 0.9);
    let json = serde_json::to_string(&span).unwrap();
    let deserialized: EvidenceSpan = serde_json::from_str(&json).unwrap();
    assert_eq!(span.text, deserialized.text);
    assert_eq!(span.segment_id, deserialized.segment_id);
}

#[test]
fn test_speaker_serialization() {
    let speaker = Speaker::new("Speaker 1".to_string()).with_name("John".to_string());
    let json = serde_json::to_string(&speaker).unwrap();
    let deserialized: Speaker = serde_json::from_str(&json).unwrap();
    assert_eq!(speaker.label, deserialized.label);
    assert_eq!(speaker.name, deserialized.name);
    assert_eq!(speaker.id, deserialized.id);
}

#[test]
fn test_extraction_output_validation_all_constraints() {
    let meeting_id = MeetingId::new();
    let mut output = ExtractionOutput::new(meeting_id, "test-model".to_string());
    let evidence = vec![EvidenceSpan::new(
        Uuid::new_v4(),
        0,
        1000,
        "test".to_string(),
        0.9,
    )];

    // Test all constraints together
    output.summary = "a".repeat(500);
    output.key_points = (0..10).map(|i| format!("point {}", i)).collect();
    output.decisions = (0..50)
        .map(|i| Decision::new(format!("D{}", i), evidence.clone(), Certainty::Explicit))
        .collect();
    output.action_items = (0..50)
        .map(|i| ActionItem::new(format!("A{}", i), evidence.clone(), Certainty::Inferred))
        .collect();
    output.topics = (0..20)
        .map(|i| {
            Topic::new(
                format!("T{}", i),
                "s".to_string(),
                evidence.clone(),
                0,
                1000,
            )
        })
        .collect();

    assert!(output.validate().is_ok());

    // Break one constraint
    output.summary = "a".repeat(501);
    assert!(output.validate().is_err());
}

#[test]
fn test_schema_generation_integration() {
    // Test that schemars can generate schemas for all exported types
    let _schema = schemars::schema_for!(MeetingId);
    let _schema = schemars::schema_for!(SpeakerId);
    let _schema = schemars::schema_for!(EvidenceSpan);
    let _schema = schemars::schema_for!(Decision);
    let _schema = schemars::schema_for!(ActionItem);
    let _schema = schemars::schema_for!(Topic);
    let _schema = schemars::schema_for!(Speaker);
    let _schema = schemars::schema_for!(TranscriptSegment);
    let _schema = schemars::schema_for!(WordTimestamp);
    let _schema = schemars::schema_for!(MeetingRecord);
    let _schema = schemars::schema_for!(ExtractionOutput);
    let _schema = schemars::schema_for!(Certainty);
    let _schema = schemars::schema_for!(ActionItemStatus);
    let _schema = schemars::schema_for!(MeetingStatus);
    let _schema = schemars::schema_for!(ModelTier);
    let _schema = schemars::schema_for!(ExtractionValidationError);
    let _schema = schemars::schema_for!(EvidenceError);
}
