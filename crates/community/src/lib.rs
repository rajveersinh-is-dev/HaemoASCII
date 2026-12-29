use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::time::Duration;

pub const DEFAULT_COMMUNITY_INDEX_URL: &str =
    "https://samet04.github.io/AsciiLive/community/index.json";
pub const DEFAULT_RELEASES_API_URL: &str =
    "https://api.github.com/repos/rajveersinh-is-dev/HaemoASCII/releases/latest";

pub const MAX_PACKAGE_FILES: usize = 60;
pub const MAX_PACKAGE_BYTES: u64 = 30 * 1024 * 1024; // 30 MB

pub const ALLOWED_EXTENSIONS: &[&str] = &["json", "js", "html", "css", "png", "jpg", "svg", "txt"];

pub const PRIVILEGED_MANIFEST_KEYS: &[&str] = &[
    "systemTile",
    "mediaTile",
    "pomodoroTile",
    "audioTile",
    "editor",
    "editorType",
    "hidden",
    "autoPlace",
];

/// Top-level index document from the static community gallery.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct CommunityIndex {
    pub version: u32,
    pub updated: String,
    pub items: Vec<CommunityEntry>,
}

/// Single wallpaper/layout entry in the community index.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct CommunityEntry {
    pub id: String,
    pub name: String,
    pub author: String,
    pub version: String,
    pub description: BTreeMap<String, String>,
    pub tags: Vec<String>,
    pub preview: String,
    pub url: String,
    pub sha256: String,
    pub size_bytes: u64,
    pub files: Vec<CommunityFile>,
}

/// File entry listed inside a community package manifest.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct CommunityFile {
    pub path: String,
    pub size: u64,
    pub sha256: String,
}

/// Parse a `CommunityIndex` from JSON.
pub fn parse_community_index(json: &str) -> Result<CommunityIndex, String> {
    serde_json::from_str(json).map_err(|e| format!("Invalid community index JSON: {e}"))
}

/// Validate a community slug (e.g. wallpaper ID). Rejects traversal, slashes, and control chars.
pub fn validate_slug(slug: &str) -> Result<(), String> {
    let s = slug.trim();
    if s.is_empty() || s.len() > 64 {
        return Err("Slug must be 1..=64 characters".into());
    }
    if s.contains("..") || s.contains('/') || s.contains('\\') {
        return Err(format!("Invalid slug '{s}': path traversal not allowed"));
    }
    if !s
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    {
        return Err(format!(
            "Invalid slug '{s}': only ASCII letters, digits, '-' and '_' allowed"
        ));
    }
    Ok(())
}

/// Validate a relative package file path and verify its extension is allowlisted.
pub fn validate_package_path(rel_path: &str) -> Result<(), String> {
    if rel_path.is_empty() || rel_path.contains('\0') {
        return Err("File path cannot be empty or contain NUL bytes".into());
    }
    if rel_path.starts_with('/')
        || rel_path.starts_with('\\')
        || rel_path.contains(':')
        || rel_path.contains('\\')
    {
        return Err(format!("Unsafe file path '{rel_path}'"));
    }
    for seg in rel_path.split('/') {
        if seg.is_empty() || seg == "." || seg == ".." {
            return Err(format!("Path traversal segment in '{rel_path}'"));
        }
    }
    let ext = rel_path
        .rsplit('.')
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    if !ALLOWED_EXTENSIONS.contains(&ext.as_str()) {
        return Err(format!(
            "Disallowed file extension '.{ext}' in '{rel_path}'"
        ));
    }
    Ok(())
}

/// Validate a community package's file count, total size, and every file path.
pub fn validate_package(files: &[CommunityFile]) -> Result<(), String> {
    if files.len() > MAX_PACKAGE_FILES {
        return Err(format!(
            "Package contains {} files (max {MAX_PACKAGE_FILES})",
            files.len()
        ));
    }
    let mut total: u64 = 0;
    for f in files {
        validate_package_path(&f.path)?;
        total = total
            .checked_add(f.size)
            .ok_or_else(|| "Package size overflow".to_string())?;
        if total > MAX_PACKAGE_BYTES {
            return Err(format!(
                "Package exceeds {MAX_PACKAGE_BYTES} byte (30 MB) limit"
            ));
        }
    }
    Ok(())
}

/// Compute lowercase hex SHA-256 digest of `bytes`.
pub fn sha256_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    let digest = hasher.finalize();
    let mut out = String::with_capacity(64);
    for b in digest {
        out.push_str(&format!("{b:02x}"));
    }
    out
}

/// Verify that `bytes` match the expected 64-character hex SHA-256 digest.
pub fn verify_sha256(bytes: &[u8], expected_hex: &str) -> Result<(), String> {
    let expected = expected_hex.trim().to_ascii_lowercase();
    if expected.len() != 64 || !expected.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("Expected SHA-256 must be a 64-character hex string".into());
    }
    let actual = sha256_hex(bytes);
    if actual != expected {
        return Err(format!(
            "SHA-256 mismatch: expected {expected}, got {actual}"
        ));
    }
    Ok(())
}

/// Strip privileged keys from a community manifest JSON object in-place.
/// Returns the list of keys that were removed.
pub fn strip_privileged_manifest_keys(manifest: &mut serde_json::Value) -> Vec<String> {
    let mut removed = Vec::new();
    if let Some(obj) = manifest.as_object_mut() {
        for &key in PRIVILEGED_MANIFEST_KEYS {
            if obj.remove(key).is_some() {
                removed.push(key.to_string());
            }
        }
    }
    removed
}

/// Release information returned by the GitHub Releases API check.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpdateInfo {
    pub version: String,
    pub html_url: String,
    pub body: String,
    pub is_newer: bool,
}

/// Parse a semver string (`v1.2.3` or `1.2.3-beta.1`) into `(major, minor, patch)`.
pub fn parse_semver(version: &str) -> Option<(u64, u64, u64)> {
    let trimmed = version
        .trim()
        .trim_start_matches('v')
        .trim_start_matches('V');
    let core = trimmed.split(['-', '+']).next()?;
    let mut parts = core.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next().unwrap_or("0").parse().ok()?;
    let patch = parts.next().unwrap_or("0").parse().ok()?;
    Some((major, minor, patch))
}

/// Compare two semver strings by `(major, minor, patch)`.
pub fn compare_semver(a: &str, b: &str) -> Option<std::cmp::Ordering> {
    Some(parse_semver(a)?.cmp(&parse_semver(b)?))
}

/// Returns `true` if `candidate` is strictly newer than `current`.
pub fn is_newer_version(current: &str, candidate: &str) -> bool {
    compare_semver(candidate, current) == Some(std::cmp::Ordering::Greater)
}

#[derive(Deserialize)]
struct GitHubRelease {
    tag_name: String,
    html_url: String,
    #[serde(default)]
    body: String,
}

/// Query GitHub Releases for the latest release of HaemoASCII.
/// Fails gracefully with an error message when offline or unreachable.
pub fn check_latest_release(current_version: &str) -> Result<UpdateInfo, String> {
    let agent = ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(5))
        .build();
    let resp = agent
        .get(DEFAULT_RELEASES_API_URL)
        .set("Accept", "application/vnd.github+json")
        .set("User-Agent", "HaemoASCII")
        .call()
        .map_err(|e| format!("Update check unavailable: {e}"))?;

    let release: GitHubRelease = resp
        .into_json()
        .map_err(|e| format!("Invalid release JSON: {e}"))?;
    let clean_ver = release
        .tag_name
        .trim()
        .trim_start_matches('v')
        .trim_start_matches('V')
        .to_string();

    Ok(UpdateInfo {
        is_newer: is_newer_version(current_version, &clean_ver),
        version: clean_ver,
        html_url: release.html_url,
        body: release.body,
    })
}

/// Fetch the static community gallery index JSON with graceful offline error handling.
pub fn fetch_community_index(url: &str) -> Result<CommunityIndex, String> {
    let agent = ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(6))
        .build();
    let text = agent
        .get(url)
        .set("User-Agent", "HaemoASCII")
        .call()
        .map_err(|e| format!("Community gallery unavailable: {e}"))?
        .into_string()
        .map_err(|e| format!("Failed reading community gallery response: {e}"))?;
    parse_community_index(&text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn path_and_slug_validation() {
        assert!(validate_slug("kirschbluete").is_ok());
        assert!(validate_slug("my_wall-01").is_ok());
        assert!(validate_slug("../evil").is_err());
        assert!(validate_slug("a/b").is_err());
        assert!(validate_slug("").is_err());

        assert!(validate_package_path("manifest.json").is_ok());
        assert!(validate_package_path("assets/bg.png").is_ok());
        assert!(validate_package_path("../secret.txt").is_err());
        assert!(validate_package_path("/etc/passwd").is_err());
        assert!(validate_package_path("C:\\evil.js").is_err());
        assert!(validate_package_path("payload.exe").is_err());
        assert!(validate_package_path("script.ps1").is_err());

        let too_many: Vec<CommunityFile> = (0..61)
            .map(|i| CommunityFile {
                path: format!("f{i}.txt"),
                size: 1,
                sha256: String::new(),
            })
            .collect();
        assert!(validate_package(&too_many).is_err());

        let too_big = vec![CommunityFile {
            path: "big.png".into(),
            size: MAX_PACKAGE_BYTES + 1,
            sha256: String::new(),
        }];
        assert!(validate_package(&too_big).is_err());
    }

    #[test]
    fn sha256_verification() {
        let data = b"hello haemoascii";
        let digest = sha256_hex(data);
        assert!(verify_sha256(data, &digest).is_ok());
        assert!(verify_sha256(data, &digest.to_uppercase()).is_ok());
        assert!(verify_sha256(b"tampered", &digest).is_err());
        assert!(verify_sha256(data, "not-a-hash").is_err());
    }

    #[test]
    fn privileged_keys_stripped() {
        let mut manifest = serde_json::json!({
            "id": "safe-wall",
            "name": "Safe",
            "systemTile": true,
            "mediaTile": true,
            "pomodoroTile": true,
            "audioTile": true,
            "editor": true,
            "editorType": "tiles",
            "hidden": true,
            "autoPlace": true
        });
        let removed = strip_privileged_manifest_keys(&mut manifest);
        assert_eq!(removed.len(), PRIVILEGED_MANIFEST_KEYS.len());
        assert_eq!(manifest["id"], "safe-wall");
        assert_eq!(manifest["name"], "Safe");
        for &k in PRIVILEGED_MANIFEST_KEYS {
            assert!(
                manifest.get(k).is_none(),
                "key '{k}' should have been stripped"
            );
        }
    }

    #[test]
    fn semver_comparison() {
        assert_eq!(parse_semver("v1.2.3"), Some((1, 2, 3)));
        assert_eq!(parse_semver("0.10.2-beta"), Some((0, 10, 2)));
        assert!(is_newer_version("0.1.0", "0.2.0"));
        assert!(is_newer_version("0.1.0", "v1.0.0"));
        assert!(!is_newer_version("1.2.0", "1.2.0"));
        assert!(!is_newer_version("2.0.0", "1.9.9"));
    }
}
