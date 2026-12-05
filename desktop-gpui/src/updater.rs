//! Codex / GrokBot / Herdr-style auto-updater for Eigna Bots desktop.
//!
//! Fetches `ReleaseManifest` from `https://eigna.ai/downloads/eigna-bots/manifest.json`,
//! compares semantic versions, streams verified downloads into `~/.config/eigna/updates/v<ver>/`
//! with fail-closed SHA-256 verification and macOS `codesign --verify --deep --strict`,
//! and spawns an atomic swap-and-relaunch helper on restart.

use crate::storage::home_dir;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

pub const DEFAULT_UPDATE_MANIFEST_URL: &str = "https://eigna.ai/downloads/eigna-bots/manifest.json";
pub const CURRENT_APP_VERSION: &str = env!("CARGO_PKG_VERSION");

const KNOWN_PLATFORM_KEYS: [&str; 5] = [
    "macos-arm64",
    "macos-x64",
    "windows-x64",
    "linux-x64",
    "linux-arm64",
];

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PlatformReleaseAsset {
    pub url: String,
    pub sha256: String,
    #[serde(default)]
    pub bytes: Option<u64>,
}

/// Normalized release manifest supporting both per-platform map schemas
/// (`platforms` or top-level `macos-arm64`/`windows-x64`/`linux-x64`/`linux-arm64`)
/// and the `files: [{ platform, url, sha256, bytes }]` array published by release CI.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ReleaseManifest {
    pub version: String,
    #[serde(default)]
    pub release_notes: String,
    #[serde(default)]
    pub published_at: Option<String>,
    pub platforms: HashMap<String, PlatformReleaseAsset>,
}

impl ReleaseManifest {
    pub fn asset_for_platform(&self, platform: &str) -> Option<&PlatformReleaseAsset> {
        self.platforms.get(platform)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum UpdateState {
    #[default]
    Idle,
    Checking,
    UpToDate {
        current: String,
    },
    Available {
        version: String,
        notes: String,
        url: String,
        sha256: String,
    },
    Downloading {
        version: String,
        percent: u8,
    },
    ReadyToRestart {
        version: String,
        staged_app_path: PathBuf,
    },
    Error(String),
}

impl UpdateState {
    pub fn is_busy(&self) -> bool {
        matches!(self, Self::Checking | Self::Downloading { .. })
    }

    pub fn has_actionable_update(&self) -> bool {
        matches!(
            self,
            Self::Available { .. } | Self::Downloading { .. } | Self::ReadyToRestart { .. }
        )
    }
}

/// Resolves the update manifest URL, honoring `EIGNA_BOTS_MANIFEST_URL` when set.
pub fn resolve_manifest_url() -> String {
    std::env::var("EIGNA_BOTS_MANIFEST_URL")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| DEFAULT_UPDATE_MANIFEST_URL.to_string())
}

/// Returns the canonical platform identifier for the running binary.
pub fn current_platform_key() -> &'static str {
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    {
        "macos-arm64"
    }
    #[cfg(all(target_os = "macos", target_arch = "x86_64"))]
    {
        "macos-x64"
    }
    #[cfg(all(target_os = "windows", target_arch = "x86_64"))]
    {
        "windows-x64"
    }
    #[cfg(all(target_os = "linux", target_arch = "aarch64"))]
    {
        "linux-arm64"
    }
    #[cfg(all(target_os = "linux", not(target_arch = "aarch64")))]
    {
        "linux-x64"
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
    {
        "unknown"
    }
}

/// Strips a leading `v` and surrounding whitespace from a version string.
pub fn normalize_version(raw: &str) -> String {
    raw.trim()
        .trim_start_matches('v')
        .trim_start_matches('V')
        .to_string()
}

/// Parses a `major.minor.patch` semantic version tuple.
pub fn parse_semver(raw: &str) -> Option<(u64, u64, u64)> {
    let clean = normalize_version(raw);
    let core = clean.split(['+', '-']).next()?.trim();
    let mut parts = core.split('.');
    let major = parts.next()?.parse::<u64>().ok()?;
    let minor = parts.next()?.parse::<u64>().ok()?;
    let patch = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    if parts.next().is_some() {
        return None;
    }
    Some((major, minor, patch))
}

/// Returns `true` strictly when `candidate` is a newer semantic version than `current`.
pub fn is_newer_version(current: &str, candidate: &str) -> bool {
    match (parse_semver(current), parse_semver(candidate)) {
        (Some(cur), Some(cand)) => cand > cur,
        _ => false,
    }
}

/// Validates that a remote update download URL uses HTTPS (allowing loopback HTTP for local tests).
pub fn validate_update_url(raw: &str) -> Result<String, String> {
    let url = raw.trim();
    if url.starts_with("https://") {
        return Ok(url.to_string());
    }
    if url.starts_with("http://127.0.0.1") || url.starts_with("http://localhost") {
        return Ok(url.to_string());
    }
    Err(format!("Update download URL must use HTTPS (got '{url}')."))
}

/// Validates a 64-character hexadecimal SHA-256 digest and returns it lowercased.
pub fn validate_sha256_hex(raw: &str) -> Result<String, String> {
    let clean = raw.trim().to_ascii_lowercase();
    if clean.len() != 64 || !clean.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("Update manifest contains an invalid SHA-256 checksum.".into());
    }
    Ok(clean)
}

fn parse_platform_asset(val: &serde_json::Value) -> Result<PlatformReleaseAsset, String> {
    let url = val
        .get("url")
        .and_then(|v| v.as_str())
        .ok_or_else(|| "Platform asset missing 'url'.".to_string())?;
    let sha256 = val
        .get("sha256")
        .and_then(|v| v.as_str())
        .ok_or_else(|| "Platform asset missing 'sha256'.".to_string())?;
    let bytes = val.get("bytes").and_then(|v| v.as_u64());
    Ok(PlatformReleaseAsset {
        url: validate_update_url(url)?,
        sha256: validate_sha256_hex(sha256)?,
        bytes,
    })
}

/// Parses a release manifest JSON payload into a normalized [`ReleaseManifest`].
pub fn parse_release_manifest(raw: &str) -> Result<ReleaseManifest, String> {
    let val: serde_json::Value =
        serde_json::from_str(raw).map_err(|err| format!("Invalid update manifest JSON: {err}"))?;
    let version_raw = val
        .get("version")
        .and_then(|v| v.as_str())
        .map(normalize_version)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "Update manifest missing 'version'.".to_string())?;
    if parse_semver(&version_raw).is_none() {
        return Err(format!(
            "Update manifest version '{version_raw}' is not valid semver."
        ));
    }
    let release_notes = val
        .get("release_notes")
        .or_else(|| val.get("releaseNotes"))
        .or_else(|| val.get("notes"))
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    let published_at = val
        .get("published_at")
        .or_else(|| val.get("publishedAt"))
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);

    let mut platforms = HashMap::new();

    // Schema A: { "platforms": { "macos-arm64": { "url": "...", "sha256": "..." } } }
    if let Some(obj) = val.get("platforms").and_then(|v| v.as_object()) {
        for (plat, entry) in obj {
            let asset = parse_platform_asset(entry)?;
            platforms.insert(plat.to_string(), asset);
        }
    }

    // Schema B: top-level platform keys ("macos-arm64", "windows-x64", "linux-x64", "linux-arm64")
    for plat in KNOWN_PLATFORM_KEYS {
        if let Some(entry) = val.get(plat) {
            if entry.is_object() {
                let asset = parse_platform_asset(entry)?;
                platforms.insert(plat.to_string(), asset);
            }
        }
    }

    // Schema C: { "files": [ { "platform": "macos-arm64", "url": "...", "sha256": "...", "bytes": 123 } ] }
    if let Some(files) = val.get("files").and_then(|v| v.as_array()) {
        for entry in files {
            let Some(plat) = entry
                .get("platform")
                .and_then(|v| v.as_str())
                .map(str::trim)
                .filter(|s| !s.is_empty())
            else {
                continue;
            };
            let asset = parse_platform_asset(entry)?;
            platforms.insert(plat.to_string(), asset);
        }
    }

    if platforms.is_empty() {
        return Err("Update manifest lists no platform downloads.".into());
    }

    Ok(ReleaseManifest {
        version: version_raw,
        release_notes,
        published_at,
        platforms,
    })
}

/// Evaluates a parsed [`ReleaseManifest`] against `current_version` and `platform`.
pub fn evaluate_manifest_against_version(
    current_version: &str,
    platform: &str,
    manifest: &ReleaseManifest,
) -> UpdateState {
    let clean_current = normalize_version(current_version);
    if !is_newer_version(&clean_current, &manifest.version) {
        return UpdateState::UpToDate {
            current: clean_current,
        };
    }
    match manifest.asset_for_platform(platform) {
        Some(asset) => UpdateState::Available {
            version: manifest.version.clone(),
            notes: if manifest.release_notes.is_empty() {
                format!("Eigna Bots v{} is ready to install.", manifest.version)
            } else {
                manifest.release_notes.clone()
            },
            url: asset.url.clone(),
            sha256: asset.sha256.clone(),
        },
        None => UpdateState::UpToDate {
            current: clean_current,
        },
    }
}

/// Returns `~/.config/eigna/updates` for a given home directory.
pub fn updates_dir_for(home: &Path) -> PathBuf {
    home.join(".config").join("eigna").join("updates")
}

/// Returns the live updates root directory (`~/.config/eigna/updates`).
pub fn updates_dir() -> PathBuf {
    updates_dir_for(&home_dir())
}

/// Returns `~/.config/eigna/updates/v<ver>/` with path-traversal protection.
pub fn version_staging_dir(base_updates_dir: &Path, version: &str) -> Result<PathBuf, String> {
    let clean = normalize_version(version);
    if parse_semver(&clean).is_none() {
        return Err(format!("Refusing to stage invalid version '{version}'."));
    }
    Ok(base_updates_dir.join(format!("v{clean}")))
}

/// Computes the lowercase hex SHA-256 digest of a byte slice.
pub fn compute_sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    bytes_to_hex(&digest)
}

fn bytes_to_hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        out.push_str(&format!("{b:02x}"));
    }
    out
}

/// Verifies a file on disk against an expected SHA-256 hex digest.
/// Fail-closed: deletes the file immediately if verification fails.
pub fn verify_sha256_file(path: &Path, expected_hex: &str) -> Result<String, String> {
    let expected = validate_sha256_hex(expected_hex)?;
    let mut file = File::open(path)
        .map_err(|err| format!("Could not open downloaded update {}: {err}", path.display()))?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let read = file
            .read(&mut buf)
            .map_err(|err| format!("Failed reading downloaded update: {err}"))?;
        if read == 0 {
            break;
        }
        hasher.update(&buf[..read]);
    }
    let actual = bytes_to_hex(&hasher.finalize());
    if actual != expected {
        let _ = fs::remove_file(path);
        return Err(format!(
            "Update SHA-256 mismatch (expected {}, got {}). Rejected tampered download.",
            &expected[..12],
            &actual[..12]
        ));
    }
    Ok(actual)
}

/// Streams bytes into `staging_dir/<filename>.part`, verifies SHA-256 fail-closed,
/// and atomically renames to `staging_dir/<filename>` only on exact digest match.
pub fn stage_verified_bytes_to_dir<F>(
    bytes: &[u8],
    expected_sha256: &str,
    staging_dir: &Path,
    filename: &str,
    mut on_progress: F,
) -> Result<PathBuf, String>
where
    F: FnMut(u8),
{
    let expected = validate_sha256_hex(expected_sha256)?;
    fs::create_dir_all(staging_dir).map_err(|err| {
        format!(
            "Could not create update staging directory {}: {err}",
            staging_dir.display()
        )
    })?;
    let safe_name = Path::new(filename)
        .file_name()
        .and_then(|s| s.to_str())
        .filter(|s| !s.is_empty())
        .unwrap_or("update.bin");
    let part_path = staging_dir.join(format!("{safe_name}.part"));
    let final_path = staging_dir.join(safe_name);

    let mut file = File::create(&part_path)
        .map_err(|err| format!("Could not create {}: {err}", part_path.display()))?;
    let mut hasher = Sha256::new();
    let total = bytes.len().max(1);
    let mut written = 0usize;
    for chunk in bytes.chunks(32 * 1024) {
        file.write_all(chunk)
            .map_err(|err| format!("Failed writing update chunk: {err}"))?;
        hasher.update(chunk);
        written += chunk.len();
        let pct = ((written * 100) / total).min(100) as u8;
        on_progress(pct);
    }
    file.flush()
        .map_err(|err| format!("Failed flushing update download: {err}"))?;
    drop(file);

    let actual = bytes_to_hex(&hasher.finalize());
    if actual != expected {
        let _ = fs::remove_file(&part_path);
        let _ = fs::remove_file(&final_path);
        return Err(format!(
            "Update SHA-256 mismatch (expected {}, got {}). Rejected tampered download.",
            &expected[..12],
            &actual[..12]
        ));
    }

    fs::rename(&part_path, &final_path).map_err(|err| {
        let _ = fs::remove_file(&part_path);
        format!("Failed finalizing verified update: {err}")
    })?;
    on_progress(100);
    Ok(final_path)
}

/// Fetches and parses the remote `ReleaseManifest` from `manifest_url`.
pub fn fetch_release_manifest(manifest_url: &str) -> Result<ReleaseManifest, String> {
    let url = validate_update_url(manifest_url)?;
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(10))
        .user_agent(format!("EignaBots/{CURRENT_APP_VERSION}"))
        .build()
        .map_err(|err| format!("Could not build update HTTP client: {err}"))?;
    let resp = client
        .get(&url)
        .header("Accept", "application/json")
        .send()
        .map_err(|err| format!("Could not reach update server: {err}"))?;
    if !resp.status().is_success() {
        return Err(format!("Update server returned HTTP {}.", resp.status()));
    }
    let raw = resp
        .text()
        .map_err(|err| format!("Could not read update manifest: {err}"))?;
    parse_release_manifest(&raw)
}

/// Checks for an update against `manifest_url` for the running app version and platform.
pub fn check_for_updates(manifest_url: &str) -> Result<UpdateState, String> {
    let manifest = fetch_release_manifest(manifest_url)?;
    Ok(evaluate_manifest_against_version(
        CURRENT_APP_VERSION,
        current_platform_key(),
        &manifest,
    ))
}

fn artifact_filename_from_url(url: &str, version: &str) -> String {
    let path_part = url.split('?').next().unwrap_or(url);
    if let Some(name) = path_part.rsplit('/').next().filter(|s| !s.is_empty()) {
        if name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_'))
        {
            return name.to_string();
        }
    }
    format!(
        "Eigna-Bots-{}-{}.bin",
        normalize_version(version),
        current_platform_key()
    )
}

/// Downloads an update artifact to `~/.config/eigna/updates/v<ver>/`, verifies exact SHA-256
/// fail-closed, extracts & verifies macOS `codesign --verify --deep --strict` when applicable,
/// and returns the path to the verified staged `.app` bundle (or installer binary on non-macOS).
pub fn download_and_stage_update<F>(
    version: &str,
    url: &str,
    expected_sha256: &str,
    cancel: &AtomicBool,
    mut on_progress: F,
) -> Result<PathBuf, String>
where
    F: FnMut(u8),
{
    let clean_url = validate_update_url(url)?;
    let expected = validate_sha256_hex(expected_sha256)?;
    let staging_dir = version_staging_dir(&updates_dir(), version)?;
    fs::create_dir_all(&staging_dir).map_err(|err| {
        format!(
            "Could not create staging directory {}: {err}",
            staging_dir.display()
        )
    })?;

    let filename = artifact_filename_from_url(&clean_url, version);
    let part_path = staging_dir.join(format!("{filename}.part"));
    let final_path = staging_dir.join(&filename);

    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(300))
        .user_agent(format!("EignaBots/{CURRENT_APP_VERSION}"))
        .build()
        .map_err(|err| format!("Could not initialize download client: {err}"))?;

    let mut resp = client
        .get(&clean_url)
        .send()
        .map_err(|err| format!("Download failed: {err}"))?;
    if !resp.status().is_success() {
        return Err(format!("Download returned HTTP {}.", resp.status()));
    }

    let total_bytes = resp.content_length().unwrap_or(0);
    let mut file = File::create(&part_path)
        .map_err(|err| format!("Could not create {}: {err}", part_path.display()))?;
    let mut hasher = Sha256::new();
    let mut downloaded: u64 = 0;
    let mut last_reported: u8 = 0;
    let mut buf = [0u8; 64 * 1024];

    loop {
        if cancel.load(Ordering::Relaxed) {
            drop(file);
            let _ = fs::remove_file(&part_path);
            return Err("Update download cancelled.".into());
        }
        let n = resp.read(&mut buf).map_err(|err| {
            let _ = fs::remove_file(&part_path);
            format!("Network read error during download: {err}")
        })?;
        if n == 0 {
            break;
        }
        file.write_all(&buf[..n]).map_err(|err| {
            let _ = fs::remove_file(&part_path);
            format!("Disk write error during download: {err}")
        })?;
        hasher.update(&buf[..n]);
        downloaded += n as u64;
        if let Some(pct_raw) = downloaded.saturating_mul(95).checked_div(total_bytes) {
            let pct = pct_raw.min(95) as u8;
            if pct > last_reported {
                last_reported = pct;
                on_progress(pct);
            }
        }
    }
    file.flush()
        .map_err(|err| format!("Failed to flush update file: {err}"))?;
    drop(file);

    let actual = bytes_to_hex(&hasher.finalize());
    if actual != expected {
        let _ = fs::remove_file(&part_path);
        let _ = fs::remove_file(&final_path);
        return Err(format!(
            "Update SHA-256 mismatch (expected {}, got {}). Rejected tampered download.",
            &expected[..12],
            &actual[..12]
        ));
    }

    fs::rename(&part_path, &final_path).map_err(|err| {
        let _ = fs::remove_file(&part_path);
        format!("Could not finalize verified download: {err}")
    })?;
    on_progress(96);

    #[cfg(target_os = "macos")]
    {
        let staged_app = extract_and_verify_macos_app(&final_path, &staging_dir)?;
        on_progress(100);
        Ok(staged_app)
    }
    #[cfg(not(target_os = "macos"))]
    {
        on_progress(100);
        Ok(final_path)
    }
}

/// Verifies a macOS `.app` bundle with `codesign --verify --deep --strict`.
/// Fail-closed: returns an error if verification fails.
pub fn verify_macos_app_codesign(app_path: &Path) -> Result<(), String> {
    let output = Command::new("codesign")
        .args(["--verify", "--deep", "--strict"])
        .arg(app_path)
        .output()
        .map_err(|err| format!("Could not invoke codesign: {err}"))?;
    if !output.status.success() {
        let detail = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(format!(
            "macOS codesign verification failed for {}: {}",
            app_path.display(),
            if detail.is_empty() {
                "invalid signature".to_string()
            } else {
                detail
            }
        ));
    }
    Ok(())
}

#[cfg(target_os = "macos")]
fn extract_and_verify_macos_app(artifact: &Path, staging_dir: &Path) -> Result<PathBuf, String> {
    let staged_app = staging_dir.join("Eigna Bots.app");
    if staged_app.exists() {
        let _ = fs::remove_dir_all(&staged_app);
    }

    let ext = artifact
        .extension()
        .and_then(|s| s.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();

    if ext == "dmg" {
        let mount_point = staging_dir.join(".dmg-mount");
        let _ = fs::remove_dir_all(&mount_point);
        fs::create_dir_all(&mount_point)
            .map_err(|err| format!("Could not create DMG mount directory: {err}"))?;

        let attach = Command::new("hdiutil")
            .args(["attach", "-nobrowse", "-readonly", "-mountpoint"])
            .arg(&mount_point)
            .arg(artifact)
            .output()
            .map_err(|err| format!("Could not attach DMG: {err}"))?;
        if !attach.status.success() {
            let _ = fs::remove_dir_all(&mount_point);
            return Err(format!(
                "Failed to mount downloaded DMG: {}",
                String::from_utf8_lossy(&attach.stderr).trim()
            ));
        }

        let copy_res = (|| -> Result<(), String> {
            let src_app = find_app_bundle_in_dir(&mount_point)
                .ok_or_else(|| "Downloaded DMG does not contain an .app bundle.".to_string())?;
            let ditto = Command::new("ditto")
                .arg(&src_app)
                .arg(&staged_app)
                .output()
                .map_err(|err| format!("Could not copy staged .app: {err}"))?;
            if !ditto.status.success() {
                return Err(format!(
                    "Failed extracting app bundle: {}",
                    String::from_utf8_lossy(&ditto.stderr).trim()
                ));
            }
            Ok(())
        })();

        let _ = Command::new("hdiutil")
            .args(["detach", "-quiet"])
            .arg(&mount_point)
            .output();
        let _ = fs::remove_dir_all(&mount_point);
        copy_res?;
    } else if ext == "zip" {
        let extract_dir = staging_dir.join(".zip-extract");
        let _ = fs::remove_dir_all(&extract_dir);
        fs::create_dir_all(&extract_dir)
            .map_err(|err| format!("Could not create ZIP extract directory: {err}"))?;
        let ditto = Command::new("ditto")
            .args(["-xk"])
            .arg(artifact)
            .arg(&extract_dir)
            .output()
            .map_err(|err| format!("Could not extract update archive: {err}"))?;
        if !ditto.status.success() {
            let _ = fs::remove_dir_all(&extract_dir);
            return Err(format!(
                "Failed extracting ZIP update: {}",
                String::from_utf8_lossy(&ditto.stderr).trim()
            ));
        }
        let src_app = find_app_bundle_in_dir(&extract_dir).ok_or_else(|| {
            let _ = fs::remove_dir_all(&extract_dir);
            "Downloaded archive does not contain an .app bundle.".to_string()
        })?;
        fs::rename(&src_app, &staged_app)
            .map_err(|err| format!("Could not stage extracted app bundle: {err}"))?;
        let _ = fs::remove_dir_all(&extract_dir);
    } else {
        return Err(format!(
            "Unsupported macOS update archive format '{}'.",
            artifact.display()
        ));
    }

    if let Err(err) = verify_macos_app_codesign(&staged_app) {
        let _ = fs::remove_dir_all(&staged_app);
        return Err(err);
    }

    Ok(staged_app)
}

#[cfg(target_os = "macos")]
fn find_app_bundle_in_dir(dir: &Path) -> Option<PathBuf> {
    let entries = fs::read_dir(dir).ok()?;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() && path.extension().and_then(|s| s.to_str()) == Some("app") {
            return Some(path);
        }
    }
    None
}

/// Resolves the running macOS `.app` bundle path (falling back to `/Applications/Eigna Bots.app`).
pub fn resolve_current_macos_app_bundle() -> PathBuf {
    if let Ok(exe) = std::env::current_exe() {
        // Expect .../Eigna Bots.app/Contents/MacOS/eigna-bots-desktop
        if let Some(bundle) = exe
            .parent()
            .and_then(|p| p.parent())
            .and_then(|p| p.parent())
        {
            if bundle.extension().and_then(|s| s.to_str()) == Some("app") {
                return bundle.to_path_buf();
            }
        }
    }
    PathBuf::from("/Applications/Eigna Bots.app")
}

/// Spawns a detached atomic swap-and-relaunch helper that waits for `current_pid` to exit,
/// replaces `target_app_path` with `staged_app_path` (with automatic `.prev` rollback on error),
/// and launches the updated app bundle.
pub fn spawn_swap_and_relaunch_helper(
    staged_app_path: &Path,
    target_app_path: &Path,
    current_pid: u32,
) -> Result<(), String> {
    if !staged_app_path.exists() {
        return Err(format!(
            "Staged update not found at {}.",
            staged_app_path.display()
        ));
    }

    #[cfg(target_os = "macos")]
    {
        verify_macos_app_codesign(staged_app_path)?;
        let script = r#"
pid="$1"
staged="$2"
target="$3"
i=0
while kill -0 "$pid" 2>/dev/null && [ "$i" -lt 150 ]; do
  sleep 0.1
  i=$((i + 1))
done
backup="${target}.prev"
rm -rf "$backup"
if [ -d "$target" ]; then
  mv "$target" "$backup" || exit 1
fi
if ditto "$staged" "$target"; then
  rm -rf "$backup"
  open -n "$target"
else
  if [ -d "$backup" ]; then
    mv "$backup" "$target"
  fi
  exit 1
fi
"#;
        Command::new("/bin/sh")
            .arg("-c")
            .arg(script)
            .arg("eigna-updater")
            .arg(current_pid.to_string())
            .arg(staged_app_path)
            .arg(target_app_path)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|err| format!("Failed to launch update helper: {err}"))?;
        Ok(())
    }

    #[cfg(not(target_os = "macos"))]
    {
        let _ = (target_app_path, current_pid);
        crate::permissions::open_target(&staged_app_path.to_string_lossy())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    const RECORDED_MAP_MANIFEST_JSON: &str = r#"{
        "version": "0.4.2",
        "release_notes": "OpenBot 1-step provider connect, auto model discovery, and instant updates.",
        "published_at": "2026-12-04T20:00:00Z",
        "platforms": {
            "macos-arm64": {
                "url": "https://eigna.ai/downloads/eigna-bots/Eigna-Bots-0.4.2-macos-arm64.dmg",
                "sha256": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
            },
            "windows-x64": {
                "url": "https://eigna.ai/downloads/eigna-bots/Eigna-Bots-0.4.2-windows-x64-setup.exe",
                "sha256": "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb"
            },
            "linux-x64": {
                "url": "https://eigna.ai/downloads/eigna-bots/Eigna-Bots-0.4.2-linux-x64.AppImage",
                "sha256": "cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc"
            },
            "linux-arm64": {
                "url": "https://eigna.ai/downloads/eigna-bots/Eigna-Bots-0.4.2-linux-arm64.AppImage",
                "sha256": "dddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd"
            }
        }
    }"#;

    const RECORDED_CI_FILES_MANIFEST_JSON: &str = r#"{
        "version": "0.4.3",
        "published_at": "2026-12-05T10:00:00Z",
        "files": [
            {
                "platform": "macos-arm64",
                "url": "https://github.com/EignaLabs/eigna-bots/releases/download/v0.4.3/Eigna-Bots-0.4.3-macos-arm64.dmg",
                "bytes": 8228322,
                "sha256": "1111111111111111111111111111111111111111111111111111111111111111"
            },
            {
                "platform": "linux-x64",
                "url": "https://github.com/EignaLabs/eigna-bots/releases/download/v0.4.3/Eigna-Bots-0.4.3-linux-x64.AppImage",
                "bytes": 11049464,
                "sha256": "2222222222222222222222222222222222222222222222222222222222222222"
            }
        ]
    }"#;

    fn fresh_temp_dir(tag: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        std::env::temp_dir().join(format!(
            "eigna-bots-updater-{tag}-{}-{nanos}",
            std::process::id()
        ))
    }

    #[test]
    fn semver_comparator_handles_numeric_versions_and_v_prefixes() {
        assert!(is_newer_version("0.4.1", "0.4.2"));
        assert!(is_newer_version("0.4.9", "0.4.10"));
        assert!(is_newer_version("0.4.1", "0.5.0"));
        assert!(is_newer_version("v0.4.1", "v1.0.0"));
        assert!(!is_newer_version("0.4.1", "0.4.1"));
        assert!(!is_newer_version("0.4.2", "0.4.1"));
        assert!(!is_newer_version("0.4.1", "not-a-version"));
    }

    #[test]
    fn parses_recorded_manifest_map_and_ci_files_schemas_and_evaluates_state() {
        let manifest = parse_release_manifest(RECORDED_MAP_MANIFEST_JSON).unwrap();
        assert_eq!(manifest.version, "0.4.2");
        assert!(manifest.release_notes.contains("OpenBot"));
        assert_eq!(manifest.platforms.len(), 4);

        let available = evaluate_manifest_against_version("0.4.1", "macos-arm64", &manifest);
        assert_eq!(
            available,
            UpdateState::Available {
                version: "0.4.2".into(),
                notes: manifest.release_notes.clone(),
                url: "https://eigna.ai/downloads/eigna-bots/Eigna-Bots-0.4.2-macos-arm64.dmg"
                    .into(),
                sha256: "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa".into(),
            }
        );

        let up_to_date = evaluate_manifest_against_version("0.4.2", "macos-arm64", &manifest);
        assert_eq!(
            up_to_date,
            UpdateState::UpToDate {
                current: "0.4.2".into()
            }
        );

        // Also accepts CI `files` array format seamlessly.
        let ci_manifest = parse_release_manifest(RECORDED_CI_FILES_MANIFEST_JSON).unwrap();
        assert_eq!(ci_manifest.version, "0.4.3");
        assert_eq!(ci_manifest.platforms.len(), 2);
        assert_eq!(
            ci_manifest.asset_for_platform("macos-arm64").unwrap().bytes,
            Some(8228322)
        );
    }

    #[test]
    fn rejects_insecure_http_urls_and_malformed_sha256_fail_closed() {
        let insecure = r#"{
            "version": "0.4.2",
            "platforms": {
                "macos-arm64": {
                    "url": "http://evil.example/Eigna-Bots.dmg",
                    "sha256": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
                }
            }
        }"#;
        assert!(parse_release_manifest(insecure).is_err());

        let bad_hash = r#"{
            "version": "0.4.2",
            "platforms": {
                "macos-arm64": {
                    "url": "https://eigna.ai/downloads/eigna-bots/Eigna-Bots.dmg",
                    "sha256": "short"
                }
            }
        }"#;
        assert!(parse_release_manifest(bad_hash).is_err());
    }

    #[test]
    fn stages_valid_download_bytes_and_rejects_tampered_sha256_fail_closed() {
        let root = fresh_temp_dir("sha256");
        let staging = version_staging_dir(&updates_dir_for(&root), "0.4.2").unwrap();
        assert!(staging.ends_with(".config/eigna/updates/v0.4.2"));

        let fake_dmg = b"recorded fake signed dmg payload bytes for unit testing";
        let expected_sha = compute_sha256_hex(fake_dmg);
        let mut progress_ticks = Vec::new();

        let staged = stage_verified_bytes_to_dir(
            fake_dmg,
            &expected_sha,
            &staging,
            "Eigna-Bots-0.4.2-macos-arm64.dmg",
            |pct| progress_ticks.push(pct),
        )
        .unwrap();
        assert!(staged.exists());
        assert_eq!(*progress_ticks.last().unwrap(), 100);
        assert_eq!(
            verify_sha256_file(&staged, &expected_sha).unwrap(),
            expected_sha
        );

        // Tampered payload MUST fail closed and leave zero tampered files behind.
        let tampered_dmg = b"tampered malicious dmg payload bytes";
        let err = stage_verified_bytes_to_dir(
            tampered_dmg,
            &expected_sha,
            &staging,
            "Eigna-Bots-0.4.2-tampered.dmg",
            |_| {},
        )
        .unwrap_err();
        assert!(err.contains("SHA-256 mismatch"));
        assert!(!staging.join("Eigna-Bots-0.4.2-tampered.dmg").exists());
        assert!(!staging.join("Eigna-Bots-0.4.2-tampered.dmg.part").exists());

        // Direct on-disk tampering must also fail closed and delete the tampered file.
        fs::write(&staged, b"corrupted after write").unwrap();
        assert!(verify_sha256_file(&staged, &expected_sha).is_err());
        assert!(!staged.exists());

        let _ = fs::remove_dir_all(&root);
    }
}
