//! Contract definitions and capability negotiation
//!
//! Defines the formal contract between frontend and backend including
//! API versioning, feature flags, and capability negotiation.

use crate::{
    error::{ErrorCode, ErrorResponse, IpcResult},
    version::ContractVersionInfo,
    CONTRACT_VERSION,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Major.Minor API version for compatibility checks
pub const API_VERSION: &str = "1.0";
/// API versions explicitly supported by this server.
pub const SUPPORTED_API_VERSIONS: &[&str] = &[API_VERSION];

/// Contract metadata for handshake
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ContractMetadata {
    pub contract_version: String,
    pub api_version: String,
    pub supported_features: Vec<String>,
    pub rust_version: String,
    pub build_timestamp: String,
}

impl ContractMetadata {
    pub fn new() -> Self {
        let version_info = ContractVersionInfo::new();
        Self {
            contract_version: version_info.version,
            api_version: version_info.api_version,
            supported_features: SUPPORTED_FEATURES.iter().map(|s| s.to_string()).collect(),
            rust_version: version_info.rust_version,
            build_timestamp: chrono::Utc::now().to_rfc3339(),
        }
    }
}

impl Default for ContractMetadata {
    fn default() -> Self {
        Self::new()
    }
}

/// Features supported by this contract version
/// New features are additive; removing a feature requires major version bump
pub const SUPPORTED_FEATURES: &[&str] = &[
    "recording",
    "transcription",
    "extraction",
    "meetings",
    "search",
    "export",
    "settings",
    "models",
    "speakers",
    "operations",
    "health",
    "audio_devices",
    "events",
    "correlation_ids",
];

/// Client capabilities sent during handshake
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ClientCapabilities {
    pub client_name: String,
    pub client_version: String,
    pub supported_api_versions: Vec<String>,
    pub requested_features: Vec<String>,
    pub max_payload_size_bytes: Option<u64>,
}

/// Server capabilities response
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ServerCapabilities {
    pub server_name: String,
    pub server_version: String,
    pub contract_version: String,
    pub api_version: String,
    pub supported_features: Vec<String>,
    pub max_payload_size_bytes: u64,
    pub deprecated_features: Vec<DeprecatedFeature>,
}

/// Deprecated feature notice
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct DeprecatedFeature {
    pub feature: String,
    pub since_version: String,
    pub removal_version: Option<String>,
    pub replacement: Option<String>,
}

/// Handshake request from client
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct HandshakeRequest {
    pub client: ClientCapabilities,
}

/// Handshake response from server
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct HandshakeResponse {
    pub server: ServerCapabilities,
    pub negotiated_api_version: String,
    pub negotiated_features: Vec<String>,
    pub warnings: Vec<String>,
}

/// Perform capability negotiation
pub fn negotiate_handshake(request: HandshakeRequest) -> IpcResult<HandshakeResponse> {
    let mut warnings = Vec::new();

    // Negotiate only an API version explicitly supported by this server.
    let negotiated_api_version = request
        .client
        .supported_api_versions
        .iter()
        .find(|version| SUPPORTED_API_VERSIONS.contains(&version.as_str()))
        .cloned()
        .ok_or_else(|| {
            ErrorResponse::new(
                ErrorCode::ApiVersionUnsupported,
                "No mutually supported API version",
            )
            .with_details(serde_json::json!({
                "client_supported_api_versions":
                    request.client.supported_api_versions.clone(),
                "server_supported_api_versions": SUPPORTED_API_VERSIONS,
            }))
        })?;

    // Negotiate features
    let mut negotiated_features = Vec::new();
    for feature in &request.client.requested_features {
        if SUPPORTED_FEATURES.contains(&feature.as_str()) {
            negotiated_features.push(feature.clone());
        } else {
            warnings.push(format!("Feature '{}' not supported", feature));
        }
    }

    // Always include core features
    for feature in ["recording", "meetings", "health"] {
        if !negotiated_features.contains(&feature.to_string()) {
            negotiated_features.push(feature.to_string());
        }
    }

    let server = ServerCapabilities {
        server_name: "localscribe-backend".to_string(),
        server_version: CONTRACT_VERSION.to_string(),
        contract_version: CONTRACT_VERSION.to_string(),
        api_version: API_VERSION.to_string(),
        supported_features: SUPPORTED_FEATURES.iter().map(|s| s.to_string()).collect(),
        max_payload_size_bytes: 10 * 1024 * 1024, // 10MB
        deprecated_features: vec![],
    };

    Ok(HandshakeResponse {
        server,
        negotiated_api_version,
        negotiated_features,
        warnings,
    })
}

/// Contract health check
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ContractHealth {
    pub status: String, // "healthy", "degraded", "unhealthy"
    pub contract_version: String,
    pub api_version: String,
    pub uptime_ms: u64,
    pub features: HashMap<String, FeatureHealth>,
}

/// Individual feature health
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct FeatureHealth {
    pub status: String, // "healthy", "degraded", "unavailable"
    pub message: Option<String>,
    pub latency_ms: Option<u64>,
}

/// Validate contract compatibility
pub fn validate_contract_version(client_version: &str) -> IpcResult<()> {
    if !crate::version::is_compatible(client_version) {
        return Err(ErrorResponse::new(
            ErrorCode::ContractVersionMismatch,
            format!(
                "Contract version {} incompatible with server {}",
                client_version, CONTRACT_VERSION
            ),
        )
        .with_details(serde_json::json!({
            "client_version": client_version,
            "server_version": CONTRACT_VERSION,
            "api_version": API_VERSION,
        })));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn negotiate_handshake_core_features_always_included() {
        let request = HandshakeRequest {
            client: ClientCapabilities {
                client_name: "test-client".to_string(),
                client_version: "1.0.0".to_string(),
                supported_api_versions: vec!["1.0".to_string()],
                requested_features: vec![],
                max_payload_size_bytes: None,
            },
        };
        let response = negotiate_handshake(request).unwrap();
        assert!(response
            .negotiated_features
            .contains(&"recording".to_string()));
        assert!(response
            .negotiated_features
            .contains(&"meetings".to_string()));
        assert!(response.negotiated_features.contains(&"health".to_string()));
    }

    #[test]
    fn negotiate_handshake_version_negotiation() {
        let request = HandshakeRequest {
            client: ClientCapabilities {
                client_name: "test-client".to_string(),
                client_version: "1.0.0".to_string(),
                supported_api_versions: vec!["1.0".to_string(), "0.9".to_string()],
                requested_features: vec!["recording".to_string()],
                max_payload_size_bytes: None,
            },
        };
        let response = negotiate_handshake(request).unwrap();
        assert_eq!(response.negotiated_api_version, "1.0");
        assert!(response
            .negotiated_features
            .contains(&"recording".to_string()));
    }

    #[test]
    fn negotiate_handshake_unsupported_feature_warnings() {
        let request = HandshakeRequest {
            client: ClientCapabilities {
                client_name: "test-client".to_string(),
                client_version: "1.0.0".to_string(),
                supported_api_versions: vec!["1.0".to_string()],
                requested_features: vec![
                    "recording".to_string(),
                    "unsupported_feature".to_string(),
                ],
                max_payload_size_bytes: None,
            },
        };
        let response = negotiate_handshake(request).unwrap();
        assert!(response
            .negotiated_features
            .contains(&"recording".to_string()));
        assert!(!response
            .negotiated_features
            .contains(&"unsupported_feature".to_string()));
        assert!(response
            .warnings
            .iter()
            .any(|w| w.contains("unsupported_feature")));
    }

    #[test]
    fn validate_contract_version_ok_for_compatible() {
        let current = crate::version::CONTRACT_VERSION;
        assert!(validate_contract_version(current).is_ok());
    }

    #[test]
    fn validate_contract_version_err_for_incompatible_major() {
        let current = crate::version::contract_version();
        let incompatible = format!("{}.0.0", current.major + 1);
        let result = validate_contract_version(&incompatible);
        assert!(result.is_err());
        assert_eq!(result.unwrap_err().code, ErrorCode::ContractVersionMismatch);
    }

    #[test]
    fn validate_contract_version_err_for_older_minor() {
        let current = crate::version::contract_version();
        if current.minor > 0 {
            let older = format!("{}.{}.0", current.major, current.minor - 1);
            let result = validate_contract_version(&older);
            assert!(result.is_err());
            assert_eq!(result.unwrap_err().code, ErrorCode::ContractVersionMismatch);
        }
    }

    #[test]
    fn negotiate_handshake_accepts_exact_supported_version_among_multiple() {
        let request = HandshakeRequest {
            client: ClientCapabilities {
                client_name: "test-client".to_string(),
                client_version: "1.0.0".to_string(),
                supported_api_versions: vec!["0.9".to_string(), "1.0".to_string()],
                requested_features: vec![],
                max_payload_size_bytes: None,
            },
        };

        let response = negotiate_handshake(request).unwrap();
        assert_eq!(response.negotiated_api_version, API_VERSION);
    }

    #[test]
    fn negotiate_handshake_rejects_unsupported_higher_version() {
        let request = HandshakeRequest {
            client: ClientCapabilities {
                client_name: "test-client".to_string(),
                client_version: "1.0.0".to_string(),
                supported_api_versions: vec!["1.1".to_string()],
                requested_features: vec![],
                max_payload_size_bytes: None,
            },
        };

        let error = negotiate_handshake(request).unwrap_err();
        assert_eq!(error.code, ErrorCode::ApiVersionUnsupported);
        assert_eq!(
            error.details.as_ref().unwrap()["client_supported_api_versions"][0],
            "1.1"
        );
        assert_eq!(
            error.details.as_ref().unwrap()["server_supported_api_versions"][0],
            API_VERSION
        );
    }

    #[test]
    fn negotiate_handshake_rejects_unsupported_lower_version() {
        let request = HandshakeRequest {
            client: ClientCapabilities {
                client_name: "test-client".to_string(),
                client_version: "1.0.0".to_string(),
                supported_api_versions: vec!["0.9".to_string()],
                requested_features: vec![],
                max_payload_size_bytes: None,
            },
        };

        let error = negotiate_handshake(request).unwrap_err();
        assert_eq!(error.code, ErrorCode::ApiVersionUnsupported);
        assert_eq!(
            error.details.as_ref().unwrap()["client_supported_api_versions"][0],
            "0.9"
        );
        assert_eq!(
            error.details.as_ref().unwrap()["server_supported_api_versions"][0],
            API_VERSION
        );
    }

    #[test]
    fn negotiate_handshake_rejects_empty_version_list() {
        let request = HandshakeRequest {
            client: ClientCapabilities {
                client_name: "test-client".to_string(),
                client_version: "1.0.0".to_string(),
                supported_api_versions: vec![],
                requested_features: vec![],
                max_payload_size_bytes: None,
            },
        };

        let error = negotiate_handshake(request).unwrap_err();
        assert_eq!(error.code, ErrorCode::ApiVersionUnsupported);
    }
}
