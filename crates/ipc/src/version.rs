//! Contract version management - single source of truth

use semver::Version;
use std::sync::OnceLock;

/// Current contract version from Cargo.toml
pub const CONTRACT_VERSION: &str = env!("CARGO_PKG_VERSION");

/// Parsed version for comparison
static PARSED_VERSION: OnceLock<Version> = OnceLock::new();

/// Get the parsed contract version
pub fn contract_version() -> &'static Version {
    PARSED_VERSION.get_or_init(|| {
        Version::parse(CONTRACT_VERSION).expect("Invalid contract version in Cargo.toml")
    })
}

/// Check if a version is compatible with the current contract
/// Returns true if major version matches and minor/patch are >= current
pub fn is_compatible(version: &str) -> bool {
    let Ok(other) = Version::parse(version) else {
        return false;
    };
    let current = contract_version();

    // Major version must match for compatibility
    if other.major != current.major {
        return false;
    }

    // Minor/patch must be >= current for backward compatibility
    other.minor >= current.minor && other.patch >= current.patch
}

/// Contract version info for handshake/health checks
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, schemars::JsonSchema)]
pub struct ContractVersionInfo {
    pub version: String,
    pub api_version: String,  // Major.Minor for API compatibility
    pub rust_version: String, // Rust toolchain used
}

impl ContractVersionInfo {
    pub fn new() -> Self {
        Self {
            version: CONTRACT_VERSION.to_string(),
            api_version: format!("{}.{}", contract_version().major, contract_version().minor),
            rust_version: option_env!("RUSTC_VERSION")
                .unwrap_or("unknown")
                .to_string(),
        }
    }
}

impl Default for ContractVersionInfo {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn is_compatible_matches_current() {
        assert!(is_compatible(CONTRACT_VERSION));
    }

    #[test]
    fn is_compatible_rejects_different_major() {
        let current = contract_version();
        let bad_major = format!("{}.0.0", current.major + 1);
        assert!(!is_compatible(&bad_major));
    }

    #[test]
    fn is_compatible_rejects_older_minor() {
        // A lower minor version is always older regardless of its patch (handles current.patch == 0).
        let current = contract_version();
        if current.minor > 0 {
            let older = format!("{}.{}.999", current.major, current.minor - 1);
            assert!(!is_compatible(&older));
        }
    }

    #[test]
    fn is_compatible_rejects_older_patch_when_patch_above_zero() {
        // Only meaningful when current.patch > 0; a lower patch at the same minor is older.
        let current = contract_version();
        if current.patch > 0 {
            let older = format!("{}.{}.{}", current.major, current.minor, current.patch - 1);
            assert!(!is_compatible(&older));
        }
    }

    #[test]
    fn is_compatible_rejects_invalid_semver() {
        assert!(!is_compatible("not-a-version"));
    }

    #[test]
    fn contract_version_info_new() {
        let info = ContractVersionInfo::new();
        assert_eq!(info.version, CONTRACT_VERSION);
        assert_eq!(
            info.api_version,
            format!("{}.{}", contract_version().major, contract_version().minor)
        );
    }
}
