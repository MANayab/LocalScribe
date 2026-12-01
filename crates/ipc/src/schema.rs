//! JSON Schema and TypeScript generation for the IPC contract
//!
//! Generates deterministic JSON Schema from Rust types using schemars 1.0
//! and converts to TypeScript declarations with proper nested object handling.

use crate::{
    contract::{
        ClientCapabilities, ContractHealth, ContractMetadata, DeprecatedFeature, FeatureHealth,
        HandshakeRequest, HandshakeResponse, ServerCapabilities,
    },
    dto::*,
    error::{CorrelationId, ErrorCategory, ErrorCode, ErrorResponse, ErrorSeverity},
    events::*,
    version::ContractVersionInfo,
    ExtractionOutput, ModelTier,
};
use anyhow::{Context, Result};
use schemars::generate::{SchemaGenerator, SchemaSettings};
use schemars::JsonSchema;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

/// Generate a self-contained JSON Schema (draft 2020-12) for a single type.
fn schema_of<T: JsonSchema>() -> Value {
    let mut gen = SchemaGenerator::new(SchemaSettings::draft2020_12());
    serde_json::to_value(gen.root_schema_for::<T>())
        .expect("schemars output is always serializable")
}

/// Types that should have their JSON schemas generated
pub struct SchemaRegistry;

impl SchemaRegistry {
    /// Get all types that need schema generation
    pub fn all_types() -> Vec<&'static str> {
        vec![
            // Recording
            "StartRecordingRequest",
            "StartRecordingResponse",
            "StopRecordingRequest",
            "StopRecordingResponse",
            "RecordingStatus",
            "RecordingSource",
            // Meetings
            "ListMeetingsRequest",
            "ListMeetingsResponse",
            "MeetingSummary",
            "GetMeetingRequest",
            "GetMeetingResponse",
            "UpdateMeetingRequest",
            "DeleteMeetingRequest",
            "DeleteMeetingResponse",
            // Transcript
            "GetTranscriptRequest",
            "GetTranscriptResponse",
            // Extraction
            "RunExtractionRequest",
            "RunExtractionResponse",
            "ExtractionStatus",
            "GetExtractionRequest",
            "GetExtractionResponse",
            "ExtractionOutput",
            // Models
            "ModelInfo",
            "ListModelsRequest",
            "ListModelsResponse",
            "ImportModelRequest",
            "ImportModelResponse",
            "DeleteModelRequest",
            "ModelTier",
            // Settings
            "AudioSettings",
            "LlmSettings",
            "AppSettings",
            "Settings",
            "GetSettingsRequest",
            "GetSettingsResponse",
            "UpdateSettingsRequest",
            "UpdateSettingsResponse",
            // Export
            "ExportFormat",
            "ExportOptions",
            "ExportMeetingRequest",
            "ExportMeetingResponse",
            // Operations
            "OperationType",
            "OperationStatus",
            "OperationProgress",
            "StartOperationRequest",
            "StartOperationResponse",
            "GetOperationRequest",
            "GetOperationResponse",
            "CancelOperationRequest",
            // Health/Info
            "HealthResponse",
            "ComponentHealth",
            "ContractInfoResponse",
            "ContractVersionInfo",
            "AudioDeviceInfo",
            "ListAudioDevicesRequest",
            "ListAudioDevicesResponse",
            // Search
            "SearchMeetingsRequest",
            "SearchMeetingsResponse",
            "SearchResult",
            "SearchMatch",
            // Speakers
            "SpeakerInfo",
            "ListSpeakersRequest",
            "ListSpeakersResponse",
            "RenameSpeakerRequest",
            "RenameSpeakerResponse",
            // Contract
            "ContractMetadata",
            "ClientCapabilities",
            "ServerCapabilities",
            "DeprecatedFeature",
            "HandshakeRequest",
            "HandshakeResponse",
            "ContractHealth",
            "FeatureHealth",
            // Error
            "ErrorCode",
            "ErrorResponse",
            "ErrorSeverity",
            "ErrorCategory",
            "CorrelationId",
            // Events
            "EventEnvelope",
            "RecordingStartedEvent",
            "TranscriptSegmentEvent",
            "RecordingStoppedEvent",
            "ExtractionStartedEvent",
            "ExtractionProgressEvent",
            "ExtractionCompletedEvent",
            "ExtractionFailedEvent",
            "OperationProgressEvent",
            "MeetingCreatedEvent",
            "MeetingUpdatedEvent",
            "MeetingDeletedEvent",
            "SettingsChangedEvent",
            "ModelImportedEvent",
            "ModelDeletedEvent",
            "ErrorOccurredEvent",
        ]
    }
}

/// Generate all JSON schemas to a directory
pub fn generate_all_schemas(output_dir: &str) -> Result<()> {
    let output_path = Path::new(output_dir);
    fs::create_dir_all(output_path).context("Failed to create schema output directory")?;

    // Generate schema for each type
    let schemas = generate_type_schemas()?;

    // Write individual schema files
    for (type_name, schema) in &schemas {
        let file_name = to_kebab_case(type_name);
        let file_path = output_path.join(format!("{}.json", file_name));
        let json = serde_json::to_string_pretty(schema).context("Failed to serialize schema")?;
        fs::write(&file_path, json).context(format!("Failed to write schema for {}", type_name))?;
    }

    // Write combined schema index
    let index_path = output_path.join("index.json");
    let index = json!({
        "$schema": "http://json-schema.org/draft-07/schema#",
        "title": "LocalScribe IPC Contract Schemas",
        "version": crate::CONTRACT_VERSION,
        "types": schemas.keys().cloned().collect::<Vec<_>>(),
    });
    fs::write(&index_path, serde_json::to_string_pretty(&index)?)
        .context("Failed to write schema index")?;

    // Write combined all-in-one schema for TypeScript generation
    let combined_path = output_path.join("combined.json");
    let combined_schema = combine_schemas(&schemas)?;
    fs::write(
        &combined_path,
        serde_json::to_string_pretty(&combined_schema)?,
    )
    .context("Failed to write combined schema")?;

    Ok(())
}

/// Generate TypeScript declarations from JSON schemas
pub fn generate_all_typescript(schema_dir: &str, output_dir: &str) -> Result<Vec<String>> {
    let schema_path = Path::new(schema_dir).join("combined.json");
    let schema_content =
        fs::read_to_string(&schema_path).context("Failed to read combined schema")?;
    let schema: Value =
        serde_json::from_str(&schema_content).context("Failed to parse combined schema")?;

    let mut generator = TypeScriptGenerator::new();
    let ts_content = generator.generate(&schema)?;

    let output_path = Path::new(output_dir);
    fs::create_dir_all(output_path).context("Failed to create TypeScript output directory")?;

    let ts_file = output_path.join("ipc-contract.d.ts");
    fs::write(&ts_file, &ts_content).context("Failed to write TypeScript declarations")?;

    Ok(vec![ts_file.to_string_lossy().to_string()])
}

/// TypeScript generator that properly handles nested objects
struct TypeScriptGenerator {
    type_map: BTreeMap<String, String>,
    definitions: BTreeMap<String, Value>,
}

impl TypeScriptGenerator {
    fn new() -> Self {
        Self {
            type_map: BTreeMap::new(),
            definitions: BTreeMap::new(),
        }
    }

    fn generate(&mut self, schema: &Value) -> Result<String> {
        // Extract definitions from combined schema
        if let Some(defs) = schema.get("definitions").or_else(|| schema.get("$defs")) {
            if let Value::Object(map) = defs {
                for (key, value) in map {
                    self.definitions.insert(key.clone(), value.clone());
                }
            }
        }

        // Also check for components/schemas (OpenAPI style)
        if let Some(components) = schema.get("components") {
            if let Some(schemas) = components.get("schemas") {
                if let Value::Object(map) = schemas {
                    for (key, value) in map {
                        self.definitions.insert(key.clone(), value.clone());
                    }
                }
            }
        }

        // Generate all types
        let mut output = String::new();
        output.push_str("// Auto-generated from LocalScribe IPC Contract JSON Schema\n");
        output.push_str("// DO NOT EDIT MANUALLY\n\n");
        output.push_str("import type { MeetingId, SpeakerId } from './core-primitives';\n\n");

        // Sort definitions for deterministic output
        let mut sorted_defs: Vec<_> = self.definitions.keys().cloned().collect();
        sorted_defs.sort();

        for def_name in sorted_defs {
            if let Some(def_schema) = self.definitions.get(&def_name).cloned() {
                let ts_type = self.generate_type(&def_name, &def_schema, 0)?;
                output.push_str(&ts_type);
                output.push_str("\n\n");
            }
        }

        Ok(output)
    }

    fn generate_type(&mut self, name: &str, schema: &Value, depth: usize) -> Result<String> {
        if depth > 50 {
            return Ok("any".to_string());
        }

        // Check for $ref
        if let Some(ref_str) = schema.get("$ref").and_then(|v| v.as_str()) {
            let ref_name = ref_str.split('/').last().unwrap_or(ref_str);
            return Ok(self.map_type_name(ref_name));
        }

        let mut ts = String::new();

        // Handle different schema types
        if let Some(enum_values) = schema.get("enum").and_then(|v| v.as_array()) {
            // Enum type
            let values: Vec<String> = enum_values
                .iter()
                .filter_map(|v| v.as_str().map(|s| format!("\"{}\"", s)))
                .collect();
            ts.push_str(&format!("export type {} = {};\n", name, values.join(" | ")));
            return Ok(ts);
        }

        if let Some(all_of) = schema.get("allOf").and_then(|v| v.as_array()) {
            // Intersection type
            let types: Vec<String> = all_of
                .iter()
                .map(|s| self.generate_inline_type(s, depth + 1))
                .collect::<Result<Vec<_>>>()?;
            ts.push_str(&format!("export type {} = {};\n", name, types.join(" & ")));
            return Ok(ts);
        }

        if let Some(any_of) = schema.get("anyOf").and_then(|v| v.as_array()) {
            // Union type
            let types: Vec<String> = any_of
                .iter()
                .map(|s| self.generate_inline_type(s, depth + 1))
                .collect::<Result<Vec<_>>>()?;
            ts.push_str(&format!("export type {} = {};\n", name, types.join(" | ")));
            return Ok(ts);
        }

        if let Some(one_of) = schema.get("oneOf").and_then(|v| v.as_array()) {
            // Union type (oneOf treated as union in TS)
            let types: Vec<String> = one_of
                .iter()
                .map(|s| self.generate_inline_type(s, depth + 1))
                .collect::<Result<Vec<_>>>()?;
            ts.push_str(&format!("export type {} = {};\n", name, types.join(" | ")));
            return Ok(ts);
        }

        // Handle object types with properties
        if let Some(props) = schema.get("properties").and_then(|v| v.as_object()) {
            let required: Vec<String> = schema
                .get("required")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|v| v.as_str().map(String::from))
                        .collect()
                })
                .unwrap_or_default();

            // Check if this is a tuple/array type
            if let Some(items) = schema.get("items") {
                let item_type = self.generate_inline_type(items, depth + 1)?;
                ts.push_str(&format!(
                    "export type {} = {};\n",
                    name,
                    format!("{}[]", item_type)
                ));
                return Ok(ts);
            }

            // Generate interface
            ts.push_str(&format!("export interface {} {{\n", name));
            let mut prop_lines = Vec::new();

            for (prop_name, prop_schema) in props {
                let is_required = required.contains(prop_name);
                let prop_ts = self.generate_inline_type(prop_schema, depth + 1)?;
                let optional = if is_required { "" } else { "?" };
                prop_lines.push(format!("  {}{}: {};", prop_name, optional, prop_ts));
            }

            ts.push_str(&prop_lines.join("\n"));
            ts.push_str("\n}\n");
            return Ok(ts);
        }

        // Handle array type
        if let Some(items) = schema.get("items") {
            let item_type = self.generate_inline_type(items, depth + 1)?;
            ts.push_str(&format!("export type {} = {}[];\n", name, item_type));
            return Ok(ts);
        }

        // Handle primitive types
        if let Some(type_val) = schema.get("type") {
            let ts_type = self.json_type_to_ts(type_val, schema)?;
            ts.push_str(&format!("export type {} = {};\n", name, ts_type));
            return Ok(ts);
        }

        // Fallback
        ts.push_str(&format!("export type {} = any;\n", name));
        Ok(ts)
    }

    fn generate_inline_type(&mut self, schema: &Value, depth: usize) -> Result<String> {
        if depth > 50 {
            return Ok("any".to_string());
        }

        // $ref
        if let Some(ref_str) = schema.get("$ref").and_then(|v| v.as_str()) {
            let ref_name = ref_str.split('/').last().unwrap_or(ref_str);
            return Ok(self.map_type_name(ref_name));
        }

        // Enum
        if let Some(enum_values) = schema.get("enum").and_then(|v| v.as_array()) {
            let values: Vec<String> = enum_values
                .iter()
                .filter_map(|v| v.as_str().map(|s| format!("\"{}\"", s)))
                .collect();
            return Ok(values.join(" | "));
        }

        // allOf
        if let Some(all_of) = schema.get("allOf").and_then(|v| v.as_array()) {
            let types: Vec<String> = all_of
                .iter()
                .map(|s| self.generate_inline_type(s, depth + 1))
                .collect::<Result<Vec<_>>>()?;
            return Ok(types.join(" & "));
        }

        // anyOf / oneOf
        if let Some(any_of) = schema
            .get("anyOf")
            .or_else(|| schema.get("oneOf"))
            .and_then(|v| v.as_array())
        {
            let types: Vec<String> = any_of
                .iter()
                .map(|s| self.generate_inline_type(s, depth + 1))
                .collect::<Result<Vec<_>>>()?;
            return Ok(types.join(" | "));
        }

        // Object with properties - THIS IS THE KEY FIX FOR NESTED OBJECTS
        if let Some(props) = schema.get("properties").and_then(|v| v.as_object()) {
            let required: Vec<String> = schema
                .get("required")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|v| v.as_str().map(String::from))
                        .collect()
                })
                .unwrap_or_default();

            let mut prop_lines = Vec::new();
            for (prop_name, prop_schema) in props {
                let is_required = required.contains(prop_name);
                let prop_ts = self.generate_inline_type(prop_schema, depth + 1)?;
                let optional = if is_required { "" } else { "?" };
                prop_lines.push(format!("{}{}: {}", prop_name, optional, prop_ts));
            }

            if prop_lines.is_empty() {
                return Ok("Record<string, unknown>".to_string());
            }

            return Ok(format!("{{ {} }}", prop_lines.join("; ")));
        }

        // Array
        if let Some(items) = schema.get("items") {
            let item_type = self.generate_inline_type(items, depth + 1)?;
            return Ok(format!("{}[]", item_type));
        }

        // Primitive
        if let Some(type_val) = schema.get("type") {
            return Ok(self.json_type_to_ts(type_val, schema)?);
        }

        // Const
        if let Some(const_val) = schema.get("const") {
            return Ok(serde_json::to_string(const_val)?);
        }

        Ok("any".to_string())
    }

    fn json_type_to_ts(&self, type_val: &Value, schema: &Value) -> Result<String> {
        match type_val {
            Value::String(s) => match s.as_str() {
                "string" => {
                    if let Some(format) = schema.get("format").and_then(|v| v.as_str()) {
                        match format {
                            "date-time" | "date" => Ok("string".to_string()),
                            "uuid" => Ok("string".to_string()),
                            "email" => Ok("string".to_string()),
                            _ => Ok("string".to_string()),
                        }
                    } else {
                        Ok("string".to_string())
                    }
                }
                "number" | "integer" => Ok("number".to_string()),
                "boolean" => Ok("boolean".to_string()),
                "null" => Ok("null".to_string()),
                "array" => Ok("unknown[]".to_string()),
                "object" => Ok("Record<string, unknown>".to_string()),
                _ => Ok("unknown".to_string()),
            },
            Value::Array(arr) => {
                // Union of types
                let types: Vec<String> = arr
                    .iter()
                    .filter_map(|v| v.as_str())
                    .map(|s| self.json_type_to_ts(&Value::String(s.to_string()), schema))
                    .collect::<Result<Vec<_>>>()?;
                Ok(types.join(" | "))
            }
            _ => Ok("unknown".to_string()),
        }
    }

    fn map_type_name(&self, name: &str) -> String {
        // Map known type names
        match name {
            "MeetingId" => "MeetingId".to_string(),
            "SpeakerId" => "SpeakerId".to_string(),
            "ModelTier" => "ModelTier".to_string(),
            "MeetingStatus" => "MeetingStatus".to_string(),
            "EvidenceSpan" => "EvidenceSpan".to_string(),
            "Certainty" => "Certainty".to_string(),
            "Decision" => "Decision".to_string(),
            "ActionItem" => "ActionItem".to_string(),
            "ActionItemStatus" => "ActionItemStatus".to_string(),
            "Topic" => "Topic".to_string(),
            "MeetingRecord" => "MeetingRecord".to_string(),
            "TranscriptSegment" => "TranscriptSegment".to_string(),
            "WordTimestamp" => "WordTimestamp".to_string(),
            "ExtractionOutput" => "ExtractionOutput".to_string(),
            _ => to_pascal_case(name),
        }
    }
}

/// Combine individual schemas into one for TypeScript generation
fn combine_schemas(schemas: &BTreeMap<String, Value>) -> Result<Value> {
    let mut combined = json!({
        "$schema": "http://json-schema.org/draft-07/schema#",
        "title": "LocalScribe IPC Contract",
        "version": crate::CONTRACT_VERSION,
        "definitions": {}
    });

    if let Some(defs) = combined
        .get_mut("definitions")
        .and_then(|v| v.as_object_mut())
    {
        for (name, schema) in schemas {
            defs.insert(name.clone(), schema.clone());
        }
    }

    Ok(combined)
}

/// Generate schemas for all types using schemars
fn generate_type_schemas() -> Result<BTreeMap<String, Value>> {
    let mut schemas = BTreeMap::new();

    // Recording
    schemas.insert(
        "StartRecordingRequest".to_string(),
        schema_of::<StartRecordingRequest>(),
    );
    schemas.insert(
        "StartRecordingResponse".to_string(),
        schema_of::<StartRecordingResponse>(),
    );
    schemas.insert(
        "StopRecordingRequest".to_string(),
        schema_of::<StopRecordingRequest>(),
    );
    schemas.insert(
        "StopRecordingResponse".to_string(),
        schema_of::<StopRecordingResponse>(),
    );
    schemas.insert(
        "RecordingStatus".to_string(),
        schema_of::<RecordingStatus>(),
    );
    schemas.insert(
        "RecordingSource".to_string(),
        schema_of::<RecordingSource>(),
    );

    // Meetings
    schemas.insert(
        "ListMeetingsRequest".to_string(),
        schema_of::<ListMeetingsRequest>(),
    );
    schemas.insert(
        "ListMeetingsResponse".to_string(),
        schema_of::<ListMeetingsResponse>(),
    );
    schemas.insert("MeetingSummary".to_string(), schema_of::<MeetingSummary>());
    schemas.insert(
        "GetMeetingRequest".to_string(),
        schema_of::<GetMeetingRequest>(),
    );
    schemas.insert(
        "GetMeetingResponse".to_string(),
        schema_of::<GetMeetingResponse>(),
    );
    schemas.insert(
        "UpdateMeetingRequest".to_string(),
        schema_of::<UpdateMeetingRequest>(),
    );
    schemas.insert(
        "DeleteMeetingRequest".to_string(),
        schema_of::<DeleteMeetingRequest>(),
    );
    schemas.insert(
        "DeleteMeetingResponse".to_string(),
        schema_of::<DeleteMeetingResponse>(),
    );

    // Transcript
    schemas.insert(
        "GetTranscriptRequest".to_string(),
        schema_of::<GetTranscriptRequest>(),
    );
    schemas.insert(
        "GetTranscriptResponse".to_string(),
        schema_of::<GetTranscriptResponse>(),
    );

    // Extraction
    schemas.insert(
        "RunExtractionRequest".to_string(),
        schema_of::<RunExtractionRequest>(),
    );
    schemas.insert(
        "RunExtractionResponse".to_string(),
        schema_of::<RunExtractionResponse>(),
    );
    schemas.insert(
        "ExtractionStatus".to_string(),
        schema_of::<ExtractionStatus>(),
    );
    schemas.insert(
        "GetExtractionRequest".to_string(),
        schema_of::<GetExtractionRequest>(),
    );
    schemas.insert(
        "GetExtractionResponse".to_string(),
        schema_of::<GetExtractionResponse>(),
    );

    // Models
    schemas.insert("ModelInfo".to_string(), schema_of::<ModelInfo>());
    schemas.insert(
        "ListModelsRequest".to_string(),
        schema_of::<ListModelsRequest>(),
    );
    schemas.insert(
        "ListModelsResponse".to_string(),
        schema_of::<ListModelsResponse>(),
    );
    schemas.insert(
        "ImportModelRequest".to_string(),
        schema_of::<ImportModelRequest>(),
    );
    schemas.insert(
        "ImportModelResponse".to_string(),
        schema_of::<ImportModelResponse>(),
    );
    schemas.insert(
        "DeleteModelRequest".to_string(),
        schema_of::<DeleteModelRequest>(),
    );
    schemas.insert("ModelTier".to_string(), schema_of::<ModelTier>());

    // Extraction
    schemas.insert("ExtractionOutput".to_string(), schema_of::<ExtractionOutput>());

    // Settings
    schemas.insert("AudioSettings".to_string(), schema_of::<AudioSettings>());
    schemas.insert("LlmSettings".to_string(), schema_of::<LlmSettings>());
    schemas.insert("AppSettings".to_string(), schema_of::<AppSettings>());
    schemas.insert("Settings".to_string(), schema_of::<Settings>());
    schemas.insert(
        "GetSettingsRequest".to_string(),
        schema_of::<GetSettingsRequest>(),
    );
    schemas.insert(
        "GetSettingsResponse".to_string(),
        schema_of::<GetSettingsResponse>(),
    );
    schemas.insert(
        "UpdateSettingsRequest".to_string(),
        schema_of::<UpdateSettingsRequest>(),
    );
    schemas.insert(
        "UpdateSettingsResponse".to_string(),
        schema_of::<UpdateSettingsResponse>(),
    );

    // Export
    schemas.insert("ExportFormat".to_string(), schema_of::<ExportFormat>());
    schemas.insert("ExportOptions".to_string(), schema_of::<ExportOptions>());
    schemas.insert(
        "ExportMeetingRequest".to_string(),
        schema_of::<ExportMeetingRequest>(),
    );
    schemas.insert(
        "ExportMeetingResponse".to_string(),
        schema_of::<ExportMeetingResponse>(),
    );

    // Operations
    schemas.insert("OperationType".to_string(), schema_of::<OperationType>());
    schemas.insert(
        "OperationStatus".to_string(),
        schema_of::<OperationStatus>(),
    );
    schemas.insert(
        "OperationProgress".to_string(),
        schema_of::<OperationProgress>(),
    );
    schemas.insert(
        "StartOperationRequest".to_string(),
        schema_of::<StartOperationRequest>(),
    );
    schemas.insert(
        "StartOperationResponse".to_string(),
        schema_of::<StartOperationResponse>(),
    );
    schemas.insert(
        "GetOperationRequest".to_string(),
        schema_of::<GetOperationRequest>(),
    );
    schemas.insert(
        "GetOperationResponse".to_string(),
        schema_of::<GetOperationResponse>(),
    );
    schemas.insert(
        "CancelOperationRequest".to_string(),
        schema_of::<CancelOperationRequest>(),
    );

    // Health/Info
    schemas.insert("HealthResponse".to_string(), schema_of::<HealthResponse>());
    schemas.insert(
        "ComponentHealth".to_string(),
        schema_of::<ComponentHealth>(),
    );
    schemas.insert(
        "ContractInfoResponse".to_string(),
        schema_of::<ContractInfoResponse>(),
    );
    schemas.insert(
        "ContractVersionInfo".to_string(),
        schema_of::<ContractVersionInfo>(),
    );
    schemas.insert(
        "AudioDeviceInfo".to_string(),
        schema_of::<AudioDeviceInfo>(),
    );
    schemas.insert(
        "ListAudioDevicesRequest".to_string(),
        schema_of::<ListAudioDevicesRequest>(),
    );
    schemas.insert(
        "ListAudioDevicesResponse".to_string(),
        schema_of::<ListAudioDevicesResponse>(),
    );

    // Search
    schemas.insert(
        "SearchMeetingsRequest".to_string(),
        schema_of::<SearchMeetingsRequest>(),
    );
    schemas.insert(
        "SearchMeetingsResponse".to_string(),
        schema_of::<SearchMeetingsResponse>(),
    );
    schemas.insert("SearchResult".to_string(), schema_of::<SearchResult>());
    schemas.insert("SearchMatch".to_string(), schema_of::<SearchMatch>());

    // Speakers
    schemas.insert("SpeakerInfo".to_string(), schema_of::<SpeakerInfo>());
    schemas.insert(
        "ListSpeakersRequest".to_string(),
        schema_of::<ListSpeakersRequest>(),
    );
    schemas.insert(
        "ListSpeakersResponse".to_string(),
        schema_of::<ListSpeakersResponse>(),
    );
    schemas.insert(
        "RenameSpeakerRequest".to_string(),
        schema_of::<RenameSpeakerRequest>(),
    );
    schemas.insert(
        "RenameSpeakerResponse".to_string(),
        schema_of::<RenameSpeakerResponse>(),
    );

    // Contract
    schemas.insert(
        "ContractMetadata".to_string(),
        schema_of::<ContractMetadata>(),
    );
    schemas.insert(
        "ClientCapabilities".to_string(),
        schema_of::<ClientCapabilities>(),
    );
    schemas.insert(
        "ServerCapabilities".to_string(),
        schema_of::<ServerCapabilities>(),
    );
    schemas.insert(
        "DeprecatedFeature".to_string(),
        schema_of::<DeprecatedFeature>(),
    );
    schemas.insert(
        "HandshakeRequest".to_string(),
        schema_of::<HandshakeRequest>(),
    );
    schemas.insert(
        "HandshakeResponse".to_string(),
        schema_of::<HandshakeResponse>(),
    );
    schemas.insert("ContractHealth".to_string(), schema_of::<ContractHealth>());
    schemas.insert("FeatureHealth".to_string(), schema_of::<FeatureHealth>());

    // Error
    schemas.insert("ErrorCode".to_string(), schema_of::<ErrorCode>());
    schemas.insert("ErrorResponse".to_string(), schema_of::<ErrorResponse>());
    schemas.insert("ErrorSeverity".to_string(), schema_of::<ErrorSeverity>());
    schemas.insert("ErrorCategory".to_string(), schema_of::<ErrorCategory>());
    schemas.insert("CorrelationId".to_string(), schema_of::<CorrelationId>());

    // Events
    schemas.insert(
        "EventEnvelope".to_string(),
        schema_of::<EventEnvelope<()>>(),
    );
    schemas.insert(
        "RecordingStartedEvent".to_string(),
        schema_of::<RecordingStartedEvent>(),
    );
    schemas.insert(
        "TranscriptSegmentEvent".to_string(),
        schema_of::<TranscriptSegmentEvent>(),
    );
    schemas.insert(
        "RecordingStoppedEvent".to_string(),
        schema_of::<RecordingStoppedEvent>(),
    );
    schemas.insert(
        "ExtractionStartedEvent".to_string(),
        schema_of::<ExtractionStartedEvent>(),
    );
    schemas.insert(
        "ExtractionProgressEvent".to_string(),
        schema_of::<ExtractionProgressEvent>(),
    );
    schemas.insert(
        "ExtractionCompletedEvent".to_string(),
        schema_of::<ExtractionCompletedEvent>(),
    );
    schemas.insert(
        "ExtractionFailedEvent".to_string(),
        schema_of::<ExtractionFailedEvent>(),
    );
    schemas.insert(
        "OperationProgressEvent".to_string(),
        schema_of::<OperationProgressEvent>(),
    );
    schemas.insert(
        "MeetingCreatedEvent".to_string(),
        schema_of::<MeetingCreatedEvent>(),
    );
    schemas.insert(
        "MeetingUpdatedEvent".to_string(),
        schema_of::<MeetingUpdatedEvent>(),
    );
    schemas.insert(
        "MeetingDeletedEvent".to_string(),
        schema_of::<MeetingDeletedEvent>(),
    );
    schemas.insert(
        "SettingsChangedEvent".to_string(),
        schema_of::<SettingsChangedEvent>(),
    );
    schemas.insert(
        "ModelImportedEvent".to_string(),
        schema_of::<ModelImportedEvent>(),
    );
    schemas.insert(
        "ModelDeletedEvent".to_string(),
        schema_of::<ModelDeletedEvent>(),
    );
    schemas.insert(
        "ErrorOccurredEvent".to_string(),
        schema_of::<ErrorOccurredEvent>(),
    );

    Ok(schemas)
}

fn to_kebab_case(s: &str) -> String {
    let mut result = String::new();
    for (i, c) in s.chars().enumerate() {
        if c.is_uppercase() && i > 0 {
            result.push('-');
        }
        result.push(c.to_lowercase().next().unwrap());
    }
    result
}

fn to_pascal_case(s: &str) -> String {
    let mut result = String::new();
    let mut capitalize = true;
    for c in s.chars() {
        if c == '_' || c == '-' {
            capitalize = true;
        } else if capitalize {
            result.push(c.to_uppercase().next().unwrap());
            capitalize = false;
        } else {
            result.push(c);
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::tempdir;

    #[test]
    fn schema_registry_all_types_is_complete_and_unique() {
        let types = SchemaRegistry::all_types();
        // Snapshot: the type registry drives the contract; changing it requires an ADR.
        assert_eq!(types.len(), 94, "Unexpected SchemaRegistry type count");
        let mut sorted = types.clone();
        sorted.sort();
        sorted.dedup();
        assert_eq!(sorted.len(), types.len(), "SchemaRegistry has duplicate type names");
    }

    #[test]
    fn generate_all_schemas_and_typescript_roundtrip() {
        let temp_dir = tempdir().expect("Failed to create temp dir");
        let schema_dir = temp_dir.path().join("schemas");
        let ts_dir = temp_dir.path().join("ts");

        // Generate schemas
        generate_all_schemas(schema_dir.to_str().unwrap()).expect("generate_all_schemas failed");

        // Verify a schema file exists for every type generate_type_schemas actually produces.
        // (Note: SchemaRegistry::all_types() may list types, e.g. ExtractionOutput, that are not
        // generated by generate_type_schemas; the registry and generator must be kept in sync but
        // the generated-file check here follows the generator.)
        let schemas = generate_type_schemas().expect("generate_type_schemas failed");
        assert_eq!(schemas.len(), 94, "Unexpected generated schema count");
        for type_name in schemas.keys() {
            let file_name = to_kebab_case(type_name);
            let file_path = schema_dir.join(format!("{}.json", file_name));
            assert!(file_path.exists(), "Missing schema file: {}", file_path.display());
        }

        // Verify index.json exists
        let index_path = schema_dir.join("index.json");
        assert!(index_path.exists(), "Missing index.json");

        // Verify combined.json exists
        let combined_path = schema_dir.join("combined.json");
        assert!(combined_path.exists(), "Missing combined.json");

        // Generate TypeScript
        let ts_files = generate_all_typescript(
            schema_dir.to_str().unwrap(),
            ts_dir.to_str().unwrap(),
        )
        .expect("generate_all_typescript failed");

        // Verify TypeScript output file exists
        assert_eq!(ts_files.len(), 1);
        let ts_file = Path::new(&ts_files[0]);
        assert!(ts_file.exists(), "TypeScript output file not created");

        // Verify TypeScript content is non-empty and contains expected types
        let ts_content = fs::read_to_string(ts_file).expect("Failed to read TypeScript file");
        assert!(!ts_content.is_empty(), "TypeScript output is empty");
        assert!(
            ts_content.contains("export interface StartRecordingRequest"),
            "Missing StartRecordingRequest in TypeScript output"
        );
        assert!(
            ts_content.contains("export interface HandshakeResponse"),
            "Missing HandshakeResponse in TypeScript output"
        );
        assert!(
            ts_content.contains("export type ErrorCode"),
            "Missing ErrorCode in TypeScript output"
        );
        assert!(
            ts_content.contains("EventEnvelope"),
            "Missing EventEnvelope in TypeScript output"
        );
    }
}
