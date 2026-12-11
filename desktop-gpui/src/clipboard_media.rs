use base64::Engine as _;
use gpui::{ClipboardEntry, ClipboardItem};
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

/// Hard ceiling on raw clipboard image bytes read from the OS or local file (16 MiB).
pub const MAX_CLIPBOARD_IMAGE_BYTES: usize = 16 * 1024 * 1024;
/// Hard ceiling on raw dropped image files read from disk (32 MiB).
pub const MAX_DROPPED_IMAGE_BYTES: usize = 32 * 1024 * 1024;
/// Intermediate ceiling for macOS `sips` PNG output decoded from a <= 32 MiB source before downscale.
#[cfg(all(target_os = "macos", not(test)))]
const MAX_CONVERTED_SIPS_BYTES: usize = 64 * 1024 * 1024;
/// Maximum width or height for persisted preview & upload images (preserving aspect ratio).
pub const MAX_PREVIEW_IMAGE_DIMENSION: u32 = 2048;
/// Maximum persisted PNG/JPEG byte length so base64 upload stays fast and under gateway caps.
pub const MAX_PREVIEW_IMAGE_BYTES: usize = 4 * 1024 * 1024;

static PASTE_SEQ: AtomicU64 = AtomicU64::new(1);

/// Classification for local filesystem paths dropped onto the desktop window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DroppedFileKind {
    Image,
    Video,
    Other,
    Unsupported,
}

/// High-level asset category used for clipboard paste ingestion and inline composer/chat previews.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClipboardAssetKind {
    Image,
    Video,
    Audio,
    Document,
}

/// Rich clipboard payload captured from GPUI or the native OS clipboard (macOS, Windows, Linux).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClipboardAssetPayload {
    Image(ClipboardImagePayload),
    Files(Vec<PathBuf>),
}

/// Raw image payload captured from the clipboard (GPUI `ClipboardEntry::Image`, Finder file copy,
/// local image path paste, or macOS `NSPasteboard` fallback).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipboardImagePayload {
    pub bytes: Vec<u8>,
    pub mime: String,
    pub filename: Option<String>,
}

/// Validated, normalized, and optionally downscaled image ready for preview and base64 upload.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NormalizedClipboardImage {
    pub bytes: Vec<u8>,
    pub mime: String,
    pub extension: &'static str,
    pub width: u32,
    pub height: u32,
}

/// Persisted clipboard or dropped image ready to stage in `AppState` and forward as `reference_image_b64`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreparedPastedImage {
    pub filename: String,
    pub path: PathBuf,
    pub mime: String,
    pub reference_image_b64: String,
    pub snippet: String,
    pub width: u32,
    pub height: u32,
    pub byte_len: usize,
}

/// Alias matching drag-and-drop image preparation semantics.
pub type PreparedImage = PreparedPastedImage;

/// Validated dropped video ready to stage into `ref_video_*` for Motion Transfer / Character Swap.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreparedDroppedVideo {
    pub filename: String,
    pub path: String,
    pub reference_video_b64: String,
}

/// Strips an optional `data:<mime>;base64,` prefix so outgoing payloads always carry raw base64.
pub fn strip_base64_data_uri_prefix(raw: &str) -> &str {
    let trimmed = raw.trim();
    if let Some(rest) = trimmed.strip_prefix("data:") {
        if let Some((_, payload)) = rest.split_once(";base64,") {
            return payload.trim();
        }
    }
    trimmed
}

/// Detects common raster image MIME types from magic bytes.
pub fn detect_image_mime_from_bytes(bytes: &[u8]) -> Option<&'static str> {
    if bytes.len() >= 8 && bytes[..8] == [0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A] {
        return Some("image/png");
    }
    if bytes.len() >= 3 && bytes[0] == 0xFF && bytes[1] == 0xD8 && bytes[2] == 0xFF {
        return Some("image/jpeg");
    }
    if bytes.len() >= 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        return Some("image/webp");
    }
    if bytes.len() >= 6 && (&bytes[..6] == b"GIF87a" || &bytes[..6] == b"GIF89a") {
        return Some("image/gif");
    }
    if bytes.len() >= 2 && &bytes[..2] == b"BM" {
        return Some("image/bmp");
    }
    if bytes.len() >= 4
        && ((bytes[0] == b'I' && bytes[1] == b'I' && bytes[2] == 42 && bytes[3] == 0)
            || (bytes[0] == b'M' && bytes[1] == b'M' && bytes[2] == 0 && bytes[3] == 42))
    {
        return Some("image/tiff");
    }
    if bytes.len() >= 12 && &bytes[4..8] == b"ftyp" {
        let brand = &bytes[8..12];
        if matches!(
            brand,
            b"heic" | b"heix" | b"hevc" | b"hevx" | b"mif1" | b"msf1"
        ) {
            return Some("image/heic");
        }
    }
    None
}

/// Returns true when `name_or_path` ends with a pasteable raster image extension.
pub fn is_pasteable_image_extension(name_or_path: &str) -> bool {
    let trimmed = name_or_path
        .trim()
        .split(['?', '#'])
        .next()
        .unwrap_or("")
        .trim();
    matches!(
        crate::engines::normalized_file_extension(trimmed).as_str(),
        "png" | "jpg" | "jpeg" | "webp" | "gif" | "bmp" | "heic" | "heif" | "tif" | "tiff"
    )
}

/// Classifies any filename or path into `Image`, `Video`, `Audio`, or `Document`.
pub fn classify_clipboard_asset_extension(name_or_path: &str) -> ClipboardAssetKind {
    let trimmed = name_or_path
        .trim()
        .split(['?', '#'])
        .next()
        .unwrap_or("")
        .trim();
    match crate::engines::normalized_file_extension(trimmed).as_str() {
        "png" | "jpg" | "jpeg" | "webp" | "gif" | "bmp" | "heic" | "heif" | "tif" | "tiff" => {
            ClipboardAssetKind::Image
        }
        "mp4" | "mov" | "m4v" | "webm" | "mkv" | "avi" => ClipboardAssetKind::Video,
        "mp3" | "wav" | "m4a" | "ogg" | "flac" | "aac" | "opus" | "aiff" | "wma" => {
            ClipboardAssetKind::Audio
        }
        _ => ClipboardAssetKind::Document,
    }
}

/// Returns a short uppercase badge label for an asset filename (e.g. `PDF`, `DOCX`, `MP3`, `MP4`).
pub fn asset_badge_label(name_or_path: &str) -> String {
    let trimmed = name_or_path
        .trim()
        .split(['?', '#'])
        .next()
        .unwrap_or("")
        .trim();
    let ext = Path::new(trimmed)
        .extension()
        .and_then(|e| e.to_str())
        .map(str::trim)
        .unwrap_or("");
    if ext.is_empty() {
        return "FILE".to_string();
    }
    let upper = ext.to_ascii_uppercase();
    if upper.len() > 6 {
        upper.chars().take(6).collect()
    } else {
        upper
    }
}

/// Formats a byte count into a concise human-readable label (`420 B`, `18.4 KB`, `3.2 MB`).
pub fn format_human_byte_size(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = 1024.0 * 1024.0;
    const GB: f64 = 1024.0 * 1024.0 * 1024.0;
    let b = bytes as f64;
    if bytes < 1024 {
        format!("{bytes} B")
    } else if b < MB {
        let kb = b / KB;
        if kb >= 100.0 {
            format!("{kb:.0} KB")
        } else {
            format!("{kb:.1} KB")
        }
    } else if b < GB {
        format!("{:.1} MB", b / MB)
    } else {
        format!("{:.2} GB", b / GB)
    }
}

/// Returns true when `name_or_path` has a recognized asset extension (image, video, audio, or document/code).
pub fn is_known_clipboard_asset_extension(name_or_path: &str) -> bool {
    let trimmed = name_or_path
        .trim()
        .split(['?', '#'])
        .next()
        .unwrap_or("")
        .trim();
    let ext = crate::engines::normalized_file_extension(trimmed);
    matches!(
        ext.as_str(),
        "png"
            | "jpg"
            | "jpeg"
            | "webp"
            | "gif"
            | "bmp"
            | "heic"
            | "heif"
            | "tif"
            | "tiff"
            | "mp4"
            | "mov"
            | "m4v"
            | "webm"
            | "mkv"
            | "avi"
            | "mp3"
            | "wav"
            | "m4a"
            | "ogg"
            | "flac"
            | "aac"
            | "opus"
            | "aiff"
            | "pdf"
            | "doc"
            | "docx"
            | "xls"
            | "xlsx"
            | "ppt"
            | "pptx"
            | "txt"
            | "md"
            | "csv"
            | "json"
            | "zip"
            | "tar"
            | "gz"
            | "rs"
            | "ts"
            | "tsx"
            | "js"
            | "jsx"
            | "py"
            | "go"
            | "swift"
            | "kt"
            | "java"
            | "c"
            | "cpp"
            | "h"
            | "html"
            | "css"
            | "yaml"
            | "yml"
            | "toml"
            | "xml"
            | "sql"
            | "sh"
            | "rtf"
            | "pages"
            | "numbers"
            | "key"
    )
}

/// Returns true when `raw` looks like a Finder / Explorer / Linux file-manager plain-text copy
/// of one or more filenames (e.g. `"quarterly.pdf"` or `"clip.mp4\nnotes.docx"`).
pub fn looks_like_clipboard_asset_filename_list(raw: &str) -> bool {
    let lines: Vec<&str> = raw
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    if lines.is_empty() || lines.len() > 24 {
        return false;
    }
    lines.iter().all(|line| {
        if line.len() > 512 {
            return false;
        }
        let unquoted = line
            .strip_prefix('"')
            .and_then(|s| s.strip_suffix('"'))
            .or_else(|| line.strip_prefix('\'').and_then(|s| s.strip_suffix('\'')))
            .unwrap_or(line)
            .trim();
        is_known_clipboard_asset_extension(unquoted)
    })
}

/// Parses a single `file://` URI, `~/...`, POSIX absolute path, or Windows path string
/// into a decoded filesystem path string (without touching the filesystem).
pub fn parse_clipboard_file_uri_str(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > 2048 || trimmed.starts_with('#') {
        return None;
    }
    let unquoted = trimmed
        .strip_prefix('"')
        .and_then(|s| s.strip_suffix('"'))
        .or_else(|| {
            trimmed
                .strip_prefix('\'')
                .and_then(|s| s.strip_suffix('\''))
        })
        .unwrap_or(trimmed)
        .trim();

    if let Some(after_scheme) = unquoted.strip_prefix("file://") {
        let stripped_host = after_scheme
            .strip_prefix("localhost")
            .unwrap_or(after_scheme);
        let decoded = percent_decode_file_url_path(stripped_host);
        let b = decoded.as_bytes();
        if b.len() >= 4
            && b[0] == b'/'
            && b[1].is_ascii_alphabetic()
            && b[2] == b':'
            && (b[3] == b'/' || b[3] == b'\\')
        {
            Some(decoded[1..].to_string())
        } else if decoded.starts_with('/') || is_windows_absolute_path(&decoded) {
            Some(decoded)
        } else {
            None
        }
    } else if let Some(rest) = unquoted.strip_prefix("~/") {
        let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE"))?;
        Some(
            PathBuf::from(home)
                .join(rest)
                .to_string_lossy()
                .into_owned(),
        )
    } else if unquoted.starts_with('/') || is_windows_absolute_path(unquoted) {
        Some(unquoted.to_string())
    } else {
        None
    }
}

/// Parses a single or multi-line `text/uri-list` or newline-separated local file paths into
/// decoded path strings, ignoring empty lines and RFC 2483 `#` comments.
pub fn parse_clipboard_file_uri_list(raw: &str) -> Vec<String> {
    let mut out = Vec::new();
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if let Some(parsed) = parse_clipboard_file_uri_str(trimmed) {
            if !out.contains(&parsed) {
                out.push(parsed);
            }
        } else {
            // If any non-comment line is plain prose rather than a path/URI, treat the whole
            // clipboard text as normal text instead of a file list.
            return Vec::new();
        }
    }
    out
}

/// Resolves a pasted local file path or `text/uri-list` into existing regular files on disk.
pub fn parse_local_asset_paths(raw: &str) -> Vec<PathBuf> {
    let candidates = parse_clipboard_file_uri_list(raw);
    if candidates.is_empty() {
        return Vec::new();
    }
    candidates
        .into_iter()
        .map(PathBuf::from)
        .filter(|p| p.is_file())
        .collect()
}

/// Classifies a dropped filesystem path into `Image`, `Video`, `Other`, or `Unsupported`
/// (directories, non-regular files, or missing paths).
pub fn classify_dropped_path(path: &Path) -> DroppedFileKind {
    if !path.is_file() {
        return DroppedFileKind::Unsupported;
    }
    match classify_clipboard_asset_extension(&path.to_string_lossy()) {
        ClipboardAssetKind::Image => DroppedFileKind::Image,
        ClipboardAssetKind::Video => DroppedFileKind::Video,
        ClipboardAssetKind::Audio | ClipboardAssetKind::Document => DroppedFileKind::Other,
    }
}

/// Returns true when `raw` is a single-line image filename or URL (for example Finder `Cmd+C`
/// putting `"portrait.jpg"` in `public.utf8-plain-text` alongside `public.file-url`).
pub fn looks_like_image_filename_or_url(raw: &str) -> bool {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > 512 || trimmed.contains(['\n', '\r']) {
        return false;
    }
    let unquoted = trimmed
        .strip_prefix('"')
        .and_then(|s| s.strip_suffix('"'))
        .or_else(|| {
            trimmed
                .strip_prefix('\'')
                .and_then(|s| s.strip_suffix('\''))
        })
        .unwrap_or(trimmed)
        .trim();
    is_pasteable_image_extension(unquoted)
}

fn percent_decode_file_url_path(raw: &str) -> String {
    let bytes = raw.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(hi), Some(lo)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2])) {
                out.push((hi << 4) | lo);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

fn is_windows_absolute_path(s: &str) -> bool {
    let b = s.as_bytes();
    (b.len() >= 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && (b[2] == b'\\' || b[2] == b'/'))
        || s.starts_with(r"\\")
}

/// Parses a single pasted local image file path or `file://` URL and verifies the file exists.
pub fn parse_local_image_path(raw: &str) -> Option<PathBuf> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > 2048 || trimmed.contains(['\n', '\r']) {
        return None;
    }
    let unquoted = trimmed
        .strip_prefix('"')
        .and_then(|s| s.strip_suffix('"'))
        .or_else(|| {
            trimmed
                .strip_prefix('\'')
                .and_then(|s| s.strip_suffix('\''))
        })
        .unwrap_or(trimmed)
        .trim();

    let candidate_str = if let Some(after_scheme) = unquoted.strip_prefix("file://") {
        let stripped_host = after_scheme
            .strip_prefix("localhost")
            .unwrap_or(after_scheme);
        let decoded = percent_decode_file_url_path(stripped_host);
        let b = decoded.as_bytes();
        if b.len() >= 4
            && b[0] == b'/'
            && b[1].is_ascii_alphabetic()
            && b[2] == b':'
            && (b[3] == b'/' || b[3] == b'\\')
        {
            decoded[1..].to_string()
        } else {
            decoded
        }
    } else if let Some(rest) = unquoted.strip_prefix("~/") {
        let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE"))?;
        PathBuf::from(home)
            .join(rest)
            .to_string_lossy()
            .into_owned()
    } else if unquoted.starts_with('/') || is_windows_absolute_path(unquoted) {
        unquoted.to_string()
    } else {
        return None;
    };

    if !is_pasteable_image_extension(&candidate_str) {
        return None;
    }
    let path = PathBuf::from(candidate_str);
    if path.is_file() {
        Some(path)
    } else {
        None
    }
}

/// Extracts raw image bytes & MIME type from a GPUI [`ClipboardItem`], if it carries an image entry.
pub fn extract_clipboard_image_from_gpui(item: &ClipboardItem) -> Option<ClipboardImagePayload> {
    for entry in item.entries() {
        if let ClipboardEntry::Image(img) = entry {
            if !img.bytes.is_empty() && img.bytes.len() <= MAX_CLIPBOARD_IMAGE_BYTES {
                let mime = detect_image_mime_from_bytes(&img.bytes)
                    .unwrap_or_else(|| img.format.mime_type())
                    .to_string();
                return Some(ClipboardImagePayload {
                    bytes: img.bytes.clone(),
                    mime,
                    filename: None,
                });
            }
        }
    }
    None
}

/// Reads any rich asset (image bitmap OR copied image/video/audio/document file paths) from a
/// GPUI [`ClipboardItem`], local file path / `text/uri-list`, or native OS clipboard fallback
/// (macOS `NSPasteboard`, Windows PowerShell `Get-Clipboard`, Linux `wl-paste` / `xclip`).
pub fn read_clipboard_asset(
    clipboard_item: Option<&ClipboardItem>,
) -> Option<ClipboardAssetPayload> {
    if let Some(item) = clipboard_item {
        if let Some(img) = extract_clipboard_image_from_gpui(item) {
            return Some(ClipboardAssetPayload::Image(img));
        }
        if let Some(text) = item.text() {
            let paths = parse_local_asset_paths(&text);
            if !paths.is_empty() {
                return Some(ClipboardAssetPayload::Files(paths));
            }
            if text.trim().is_empty()
                || looks_like_image_filename_or_url(&text)
                || looks_like_clipboard_asset_filename_list(&text)
            {
                if let Some(native) = read_os_clipboard_asset() {
                    return Some(native);
                }
            }
            return None;
        }
    }

    read_os_clipboard_asset()
}

fn read_os_clipboard_asset() -> Option<ClipboardAssetPayload> {
    #[cfg(all(target_os = "macos", not(test)))]
    {
        read_macos_pasteboard_asset()
    }
    #[cfg(all(target_os = "windows", not(test)))]
    {
        read_windows_clipboard_asset()
    }
    #[cfg(all(target_os = "linux", not(test)))]
    {
        read_linux_clipboard_asset()
    }
    #[cfg(any(
        test,
        not(any(target_os = "macos", target_os = "windows", target_os = "linux"))
    ))]
    {
        None
    }
}

/// Copies a local asset file onto the OS clipboard so the user can paste it into Finder,
/// Explorer, Slack, Messages, or back into Eigna Bots. For images on macOS, writes both the
/// file URL and raw image data.
pub fn copy_file_to_system_clipboard(path: &Path) -> Result<(), String> {
    if !path.is_file() {
        return Err(format!("File not found: {}", path.display()));
    }
    #[cfg(all(target_os = "macos", not(test)))]
    {
        let p_str = path.to_string_lossy().to_string();
        let status = run_osascript_jxa_bounded(MACOS_PASTEBOARD_WRITE_FILE_JXA, &[&p_str], 4);
        if status.as_deref() == Some("OK") {
            return Ok(());
        }
        Err("Could not copy file to macOS clipboard.".into())
    }
    #[cfg(all(target_os = "windows", not(test)))]
    {
        let escaped = path.to_string_lossy().replace('\'', "''");
        let script = format!("Set-Clipboard -LiteralPath '{escaped}'");
        let mut cmd = std::process::Command::new("powershell");
        cmd.args(["-NoProfile", "-NonInteractive", "-Command", &script]);
        if run_command_bounded(&mut cmd, 4).is_some() {
            return Ok(());
        }
        Err("Could not copy file to Windows clipboard.".into())
    }
    #[cfg(all(target_os = "linux", not(test)))]
    {
        let uri = format!("file://{}\n", path.to_string_lossy());
        for (bin, args) in [
            ("wl-copy", &["--type", "text/uri-list"][..]),
            (
                "xclip",
                &["-selection", "clipboard", "-t", "text/uri-list"][..],
            ),
        ] {
            if let Ok(mut child) = std::process::Command::new(bin)
                .args(args)
                .stdin(std::process::Stdio::piped())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .spawn()
            {
                if let Some(mut stdin) = child.stdin.take() {
                    use std::io::Write as _;
                    let _ = stdin.write_all(uri.as_bytes());
                }
                if child.wait().map(|s| s.success()).unwrap_or(false) {
                    return Ok(());
                }
            }
        }
        Err("Could not copy file to Linux clipboard (install wl-copy or xclip).".into())
    }
    #[cfg(any(
        test,
        not(any(target_os = "macos", target_os = "windows", target_os = "linux"))
    ))]
    {
        Ok(())
    }
}

/// Reads an image from a GPUI [`ClipboardItem`], local image path string, or (on macOS) the
/// native `NSPasteboard` fallback for Finder file copies, screenshots, TIFF, and HEIC images.
pub fn read_clipboard_image_bytes(
    clipboard_item: Option<&ClipboardItem>,
) -> Option<ClipboardImagePayload> {
    if let Some(item) = clipboard_item {
        if let Some(img) = extract_clipboard_image_from_gpui(item) {
            return Some(img);
        }
        if let Some(text) = item.text() {
            if let Some(path) = parse_local_image_path(&text) {
                return read_local_image_payload(&path);
            }
            #[cfg(all(target_os = "macos", not(test)))]
            if text.trim().is_empty() || looks_like_image_filename_or_url(&text) {
                if let Some(img) = read_macos_pasteboard_image() {
                    return Some(img);
                }
            }
            return None;
        }
    }

    #[cfg(all(target_os = "macos", not(test)))]
    {
        read_macos_pasteboard_image()
    }
    #[cfg(not(all(target_os = "macos", not(test))))]
    {
        None
    }
}

fn read_local_image_payload(path: &Path) -> Option<ClipboardImagePayload> {
    let meta = std::fs::metadata(path).ok()?;
    if meta.len() == 0 || meta.len() > MAX_CLIPBOARD_IMAGE_BYTES as u64 {
        return None;
    }
    let bytes = std::fs::read(path).ok()?;
    let filename = path
        .file_name()
        .and_then(|s| s.to_str())
        .map(str::to_string);
    let mime = detect_image_mime_from_bytes(&bytes)
        .unwrap_or_else(|| mime_for_extension(filename.as_deref().unwrap_or("")))
        .to_string();
    Some(ClipboardImagePayload {
        bytes,
        mime,
        filename,
    })
}

fn mime_for_extension(name: &str) -> &'static str {
    match crate::engines::normalized_file_extension(name).as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "gif" => "image/gif",
        "bmp" => "image/bmp",
        "heic" | "heif" => "image/heic",
        "tif" | "tiff" => "image/tiff",
        _ => "image/png",
    }
}

/// Resolves `~/.config/eigna/workspaces/<scope-or-home>/attachments` cleanly.
pub fn workspace_attachments_dir(scope_id: &str) -> Result<PathBuf, String> {
    let base = crate::storage::bot_workspace_dir(scope_id)
        .or_else(|_| crate::storage::bot_workspace_dir("home"))?;
    Ok(base.join("attachments"))
}

/// Validates, decodes, downscales (`<= 2048px` preserving aspect ratio), and encodes clipboard
/// image bytes cleanly to PNG or JPEG (`<= 4 MiB`).
pub fn normalize_clipboard_image(
    raw_bytes: &[u8],
    mime_hint: Option<&str>,
) -> Result<NormalizedClipboardImage, String> {
    normalize_image_bytes_with_limit(raw_bytes, mime_hint, MAX_CLIPBOARD_IMAGE_BYTES, "paste")
}

fn normalize_image_bytes_with_limit(
    raw_bytes: &[u8],
    mime_hint: Option<&str>,
    max_input_bytes: usize,
    action_label: &str,
) -> Result<NormalizedClipboardImage, String> {
    if raw_bytes.is_empty() {
        return Err("Image is empty.".into());
    }
    if raw_bytes.len() > max_input_bytes {
        let cap_mib = max_input_bytes / (1024 * 1024);
        return Err(format!(
            "Image ({:.1} MiB) exceeds the {cap_mib} MiB {action_label} limit.",
            raw_bytes.len() as f64 / (1024.0 * 1024.0)
        ));
    }

    let detected_mime = detect_image_mime_from_bytes(raw_bytes)
        .or(mime_hint)
        .unwrap_or("image/png");

    let owned_converted: Vec<u8>;
    let decodable_bytes: &[u8] = if matches!(detected_mime, "image/tiff" | "image/heic") {
        #[cfg(all(target_os = "macos", not(test)))]
        {
            owned_converted = convert_macos_image_to_png(raw_bytes)?;
            &owned_converted
        }
        #[cfg(not(all(target_os = "macos", not(test))))]
        {
            owned_converted = Vec::new();
            let _ = &owned_converted;
            return Err(format!(
                "Unsupported clipboard image format ({detected_mime}). Copy a PNG, JPEG, or WebP image."
            ));
        }
    } else {
        raw_bytes
    };

    let effective_mime = detect_image_mime_from_bytes(decodable_bytes).unwrap_or(detected_mime);
    let img = image::load_from_memory(decodable_bytes)
        .map_err(|err| format!("Could not decode clipboard image: {err}"))?;
    let orig_w = img.width();
    let orig_h = img.height();
    if orig_w == 0 || orig_h == 0 {
        return Err("Clipboard image has zero dimensions.".into());
    }

    let needs_resize = orig_w > MAX_PREVIEW_IMAGE_DIMENSION || orig_h > MAX_PREVIEW_IMAGE_DIMENSION;

    // Fast path: already valid PNG/JPEG within dimension and byte caps.
    if !needs_resize && decodable_bytes.len() <= MAX_PREVIEW_IMAGE_BYTES {
        if effective_mime == "image/png" {
            return Ok(NormalizedClipboardImage {
                bytes: decodable_bytes.to_vec(),
                mime: "image/png".into(),
                extension: "png",
                width: orig_w,
                height: orig_h,
            });
        }
        if effective_mime == "image/jpeg" {
            return Ok(NormalizedClipboardImage {
                bytes: decodable_bytes.to_vec(),
                mime: "image/jpeg".into(),
                extension: "jpg",
                width: orig_w,
                height: orig_h,
            });
        }
    }

    let resized = if needs_resize {
        img.resize(
            MAX_PREVIEW_IMAGE_DIMENSION,
            MAX_PREVIEW_IMAGE_DIMENSION,
            image::imageops::FilterType::Lanczos3,
        )
    } else {
        img
    };
    let out_w = resized.width();
    let out_h = resized.height();

    // Prefer PNG for non-JPEG inputs when it fits cleanly inside 4 MiB; otherwise encode JPEG.
    if effective_mime != "image/jpeg" {
        let mut png_buf = Vec::new();
        if resized
            .write_to(&mut Cursor::new(&mut png_buf), image::ImageFormat::Png)
            .is_ok()
            && !png_buf.is_empty()
            && png_buf.len() <= MAX_PREVIEW_IMAGE_BYTES
        {
            return Ok(NormalizedClipboardImage {
                bytes: png_buf,
                mime: "image/png".into(),
                extension: "png",
                width: out_w,
                height: out_h,
            });
        }
    }

    for quality in [88u8, 78u8] {
        let jpg = encode_jpeg_rgb8(&resized, quality)?;
        if jpg.len() <= MAX_PREVIEW_IMAGE_BYTES {
            return Ok(NormalizedClipboardImage {
                bytes: jpg,
                mime: "image/jpeg".into(),
                extension: "jpg",
                width: out_w,
                height: out_h,
            });
        }
    }

    // Final safety downscale to 1280px JPEG quality 80 for extremely noisy 2048px images.
    let compact = resized.resize(1280, 1280, image::imageops::FilterType::Lanczos3);
    let compact_w = compact.width();
    let compact_h = compact.height();
    let jpg = encode_jpeg_rgb8(&compact, 80)?;
    if jpg.len() > MAX_PREVIEW_IMAGE_BYTES {
        return Err(format!(
            "Clipboard image still exceeds the 4 MiB limit after resizing ({:.1} MiB).",
            jpg.len() as f64 / (1024.0 * 1024.0)
        ));
    }
    Ok(NormalizedClipboardImage {
        bytes: jpg,
        mime: "image/jpeg".into(),
        extension: "jpg",
        width: compact_w,
        height: compact_h,
    })
}

fn encode_jpeg_rgb8(img: &image::DynamicImage, quality: u8) -> Result<Vec<u8>, String> {
    let rgb = img.to_rgb8();
    let mut buf = Vec::new();
    let mut encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut buf, quality);
    encoder
        .encode(
            rgb.as_raw(),
            rgb.width(),
            rgb.height(),
            image::ExtendedColorType::Rgb8,
        )
        .map_err(|err| format!("Failed encoding clipboard image as JPEG: {err}"))?;
    Ok(buf)
}

/// Normalizes raw clipboard image bytes, saves a preview file into `attachments_dir`
/// (`pasted-<ts>.png` or `.jpg`), and returns clean base64 ready for `reference_image_b64`.
pub fn prepare_and_save_pasted_image(
    raw_bytes: &[u8],
    mime_hint: Option<&str>,
    suggested_filename: Option<&str>,
    attachments_dir: &Path,
) -> Result<PreparedPastedImage, String> {
    prepare_and_save_image_with_limit(
        raw_bytes,
        mime_hint,
        suggested_filename,
        attachments_dir,
        MAX_CLIPBOARD_IMAGE_BYTES,
        "paste",
    )
}

fn prepare_and_save_image_with_limit(
    raw_bytes: &[u8],
    mime_hint: Option<&str>,
    suggested_filename: Option<&str>,
    attachments_dir: &Path,
    max_input_bytes: usize,
    action_label: &str,
) -> Result<PreparedPastedImage, String> {
    let normalized =
        normalize_image_bytes_with_limit(raw_bytes, mime_hint, max_input_bytes, action_label)?;
    std::fs::create_dir_all(attachments_dir).map_err(|err| {
        format!(
            "Could not create attachments directory {}: {err}",
            attachments_dir.display()
        )
    })?;

    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let seq = PASTE_SEQ.fetch_add(1, Ordering::Relaxed);
    let disk_name = format!("pasted-{ts}-{seq}.{}", normalized.extension);
    let path = attachments_dir.join(&disk_name);
    std::fs::write(&path, &normalized.bytes)
        .map_err(|err| format!("Could not save preview image to {}: {err}", path.display()))?;

    let display_filename = suggested_filename
        .map(str::trim)
        .filter(|s| !s.is_empty() && !s.contains(['/', '\\', '\0']))
        .map(|raw| {
            if crate::engines::is_image_attachment(raw) {
                raw.to_string()
            } else {
                format!("{raw}.{}", normalized.extension)
            }
        })
        .unwrap_or_else(|| disk_name.clone());

    let reference_image_b64 = base64::engine::general_purpose::STANDARD.encode(&normalized.bytes);
    let byte_len = normalized.bytes.len();
    let snippet = format!(
        "(Image {}x{}, {} bytes)",
        normalized.width, normalized.height, byte_len
    );

    Ok(PreparedPastedImage {
        filename: display_filename,
        path,
        mime: normalized.mime,
        reference_image_b64,
        snippet,
        width: normalized.width,
        height: normalized.height,
        byte_len,
    })
}

/// Validates and loads a dropped local image file (`<= 32 MiB`), converting Apple formats
/// (`.heic`, `.heif`, `.tiff`, `.tif`, `.bmp`) to PNG via `/usr/bin/sips` on macOS when needed,
/// then normalizes (`<= 2048px`, `<= 4 MiB` PNG/JPEG) and saves a local preview file.
pub fn load_and_prepare_dropped_image(
    path: &Path,
    attachments_dir: &Path,
) -> Result<PreparedImage, String> {
    let meta = std::fs::metadata(path)
        .map_err(|err| format!("Could not read dropped image metadata: {err}"))?;
    if !meta.is_file() {
        return Err("Dropped item is not a regular image file.".into());
    }
    if meta.len() == 0 {
        return Err("Dropped image file is empty.".into());
    }
    if meta.len() > MAX_DROPPED_IMAGE_BYTES as u64 {
        return Err(format!(
            "Dropped image ({:.1} MiB) exceeds the 32 MiB limit.",
            meta.len() as f64 / (1024.0 * 1024.0)
        ));
    }

    let filename = path.file_name().and_then(|s| s.to_str());
    #[cfg(all(target_os = "macos", not(test)))]
    {
        let ext = crate::engines::normalized_file_extension(filename.unwrap_or(""));
        if matches!(ext.as_str(), "heic" | "heif" | "tiff" | "tif") {
            let png_bytes = convert_macos_file_to_png_via_sips(path)?;
            return prepare_and_save_image_with_limit(
                &png_bytes,
                Some("image/png"),
                filename,
                attachments_dir,
                MAX_CONVERTED_SIPS_BYTES,
                "drop",
            );
        }
    }

    let raw_bytes =
        std::fs::read(path).map_err(|err| format!("Could not read dropped image: {err}"))?;
    let mime_hint = detect_image_mime_from_bytes(&raw_bytes)
        .unwrap_or_else(|| mime_for_extension(filename.unwrap_or("")));

    let direct_res = prepare_and_save_image_with_limit(
        &raw_bytes,
        Some(mime_hint),
        filename,
        attachments_dir,
        MAX_DROPPED_IMAGE_BYTES,
        "drop",
    );
    #[cfg(all(target_os = "macos", not(test)))]
    if direct_res.is_err() {
        if let Ok(png_bytes) = convert_macos_file_to_png_via_sips(path) {
            return prepare_and_save_image_with_limit(
                &png_bytes,
                Some("image/png"),
                filename,
                attachments_dir,
                MAX_CONVERTED_SIPS_BYTES,
                "drop",
            );
        }
    }
    direct_res
}

/// Validates and base64-encodes a dropped video (`.mp4`, `.mov`, `.m4v`, `.webm`) reusing the
/// same cap and container validation as `+ -> Add driving video`.
pub fn load_dropped_video(path: &Path) -> Result<PreparedDroppedVideo, String> {
    let name = path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("video.mp4")
        .to_string();
    let meta = std::fs::metadata(path)
        .map_err(|err| format!("Could not read metadata for {name}: {err}"))?;
    if !meta.is_file() {
        return Err("Dropped item is not a regular video file.".into());
    }
    if !crate::engines::is_supported_reference_video_extension(&name) {
        return Err("Dropped video must be an .mp4, .mov, .m4v, or .webm file.".into());
    }
    if meta.len() > crate::executor::MAX_REFERENCE_VIDEO_BYTES as u64 {
        return Err(format!(
            "Dropped video ({:.1} MiB) exceeds the 28 MiB limit.",
            meta.len() as f64 / (1024.0 * 1024.0)
        ));
    }
    let bytes = std::fs::read(path).map_err(|err| format!("Could not read {name}: {err}"))?;
    crate::executor::validate_reference_video_bytes(&bytes)?;
    let reference_video_b64 = base64::engine::general_purpose::STANDARD.encode(&bytes);
    Ok(PreparedDroppedVideo {
        filename: name,
        path: path.to_string_lossy().to_string(),
        reference_video_b64,
    })
}

/// Human-friendly label shown next to the composer thumbnail preview card.
pub fn composer_image_display_label(filename: &str) -> String {
    let trimmed = filename.trim();
    if trimmed.is_empty() || trimmed.starts_with("pasted-") {
        "Clipboard image".to_string()
    } else {
        trimmed.to_string()
    }
}

#[cfg(all(target_os = "macos", not(test)))]
const MACOS_PASTEBOARD_READ_JXA: &str = r#"
ObjC.import("Foundation");
ObjC.import("AppKit");

function writePngFromImage(nsImg, outPath) {
  if (!nsImg || nsImg.isNil()) return false;
  var tiff = nsImg.TIFFRepresentation;
  if (!tiff || tiff.isNil()) return false;
  var rep = $.NSBitmapImageRep.imageRepWithData(tiff);
  if (!rep || rep.isNil()) return false;
  var png = rep.representationUsingTypeProperties($.NSBitmapImageFileTypePNG, $.NSDictionary.dictionary);
  if (!png || png.isNil() || png.length === 0 || png.length > 16777216) return false;
  return png.writeToFileAtomically($(outPath), true);
}

function run(argv) {
  var outPath = argv[0];
  var pb = $.NSPasteboard.generalPasteboard;

  var filePaths = [];
  var filenamesProp = pb.propertyListForType($("NSFilenamesPboardType"));
  if (filenamesProp && !filenamesProp.isNil()) {
    var fcount = filenamesProp.count ? filenamesProp.count : 0;
    for (var fi = 0; fi < fcount; fi++) {
      var fp = ObjC.unwrap(filenamesProp.objectAtIndex(fi));
      if (fp && typeof fp === "string" && fp.length > 0) {
        filePaths.push(fp);
      }
    }
  }
  if (filePaths.length === 0) {
    var fileUrlStr = pb.stringForType($.NSPasteboardTypeFileURL);
    if (fileUrlStr && !fileUrlStr.isNil()) {
      var url = $.NSURL.URLWithString(fileUrlStr);
      if (url && !url.isNil()) {
        var filePath = ObjC.unwrap(url.path);
        if (filePath && filePath.length > 0) {
          filePaths.push(filePath);
        }
      }
    }
  }
  if (filePaths.length > 0) {
    return "FILES:" + filePaths.join("\n");
  }

  var pngData = pb.dataForType($("public.png"));
  if (pngData && !pngData.isNil() && pngData.length > 0 && pngData.length <= 16777216) {
    if (pngData.writeToFileAtomically($(outPath), true)) {
      return "PNG:";
    }
  }

  var jpgData = pb.dataForType($("public.jpeg"));
  if (jpgData && !jpgData.isNil() && jpgData.length > 0 && jpgData.length <= 16777216) {
    if (jpgData.writeToFileAtomically($(outPath), true)) {
      return "JPG:";
    }
  }

  var types = pb.types;
  var count = types ? types.count : 0;
  var hasImageType = false;
  for (var i = 0; i < count; i++) {
    var t = ObjC.unwrap(types.objectAtIndex(i));
    if (t === "public.tiff" || t === "public.webp" || t === "com.compuserve.gif" || t === "com.microsoft.bmp" || t === "public.heic") {
      hasImageType = true;
      break;
    }
  }
  if (hasImageType) {
    var nsImg = $.NSImage.alloc.initWithPasteboard(pb);
    if (writePngFromImage(nsImg, outPath)) {
      return "PNG:";
    }
  }

  return "NONE";
}
"#;

#[cfg(all(target_os = "macos", not(test)))]
const MACOS_PASTEBOARD_WRITE_FILE_JXA: &str = r#"
ObjC.import("Foundation");
ObjC.import("AppKit");

function run(argv) {
  var filePath = argv[0];
  var url = $.NSURL.fileURLWithPath($(filePath));
  if (!url || url.isNil()) return "ERR";
  var pb = $.NSPasteboard.generalPasteboard;
  pb.clearContents;
  var objs = $.NSMutableArray.arrayWithObject(url);
  if (/\.(png|jpe?g|webp|gif|bmp|heic|heif|tiff?)$/i.test(filePath)) {
    var img = $.NSImage.alloc.initWithContentsOfFile($(filePath));
    if (img && !img.isNil()) {
      objs.addObject(img);
    }
  }
  return pb.writeObjects(objs) ? "OK" : "ERR";
}
"#;

#[cfg(all(target_os = "macos", not(test)))]
const MACOS_CONVERT_TO_PNG_JXA: &str = r#"
ObjC.import("Foundation");
ObjC.import("AppKit");

function run(argv) {
  var inPath = argv[0];
  var outPath = argv[1];
  var img = $.NSImage.alloc.initWithContentsOfFile($(inPath));
  if (!img || img.isNil()) return "ERR";
  var tiff = img.TIFFRepresentation;
  if (!tiff || tiff.isNil()) return "ERR";
  var rep = $.NSBitmapImageRep.imageRepWithData(tiff);
  if (!rep || rep.isNil()) return "ERR";
  var png = rep.representationUsingTypeProperties($.NSBitmapImageFileTypePNG, $.NSDictionary.dictionary);
  if (!png || png.isNil() || png.length === 0 || png.length > 16777216) return "ERR";
  return png.writeToFileAtomically($(outPath), true) ? "OK" : "ERR";
}
"#;

#[cfg(not(test))]
fn run_command_bounded(cmd: &mut std::process::Command, timeout_secs: u64) -> Option<Vec<u8>> {
    use std::process::Stdio;
    use std::time::{Duration, Instant};

    cmd.stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());

    let mut child = cmd.spawn().ok()?;
    let deadline = Instant::now() + Duration::from_secs(timeout_secs);
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                if !status.success() {
                    return None;
                }
                let out = child.wait_with_output().ok()?;
                return Some(out.stdout);
            }
            Ok(None) => {
                if Instant::now() >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    return None;
                }
                std::thread::sleep(Duration::from_millis(15));
            }
            Err(_) => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    }
}

#[cfg(all(target_os = "macos", not(test)))]
fn run_osascript_jxa_bounded(script: &str, args: &[&str], timeout_secs: u64) -> Option<String> {
    let mut cmd = std::process::Command::new("/usr/bin/osascript");
    cmd.arg("-l")
        .arg("JavaScript")
        .arg("-e")
        .arg(script)
        .args(args);
    let stdout = run_command_bounded(&mut cmd, timeout_secs)?;
    Some(String::from_utf8_lossy(&stdout).trim().to_string())
}

#[cfg(all(target_os = "macos", not(test)))]
fn convert_macos_file_to_png_via_sips(src: &Path) -> Result<Vec<u8>, String> {
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let seq = PASTE_SEQ.fetch_add(1, Ordering::Relaxed);
    let tmp_out = std::env::temp_dir().join(format!(
        "eigna-sips-out-{}-{ts}-{seq}.png",
        std::process::id()
    ));

    let mut cmd = std::process::Command::new("/usr/bin/sips");
    cmd.args(["-s", "format", "png"])
        .arg(src)
        .arg("--out")
        .arg(&tmp_out);

    let ok = run_command_bounded(&mut cmd, 8).is_some();
    let res = if ok {
        std::fs::read(&tmp_out)
            .map_err(|err| format!("Could not read converted PNG from sips: {err}"))
            .and_then(|bytes| {
                if bytes.is_empty() {
                    Err("sips produced an empty PNG.".into())
                } else {
                    Ok(bytes)
                }
            })
    } else {
        Err("Could not convert image to PNG with macOS sips.".into())
    };
    let _ = std::fs::remove_file(&tmp_out);
    res
}

#[cfg(all(target_os = "macos", not(test)))]
fn read_macos_pasteboard_asset() -> Option<ClipboardAssetPayload> {
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let seq = PASTE_SEQ.fetch_add(1, Ordering::Relaxed);
    let tmp_out = std::env::temp_dir().join(format!(
        "eigna-pasteboard-{}-{ts}-{seq}.img",
        std::process::id()
    ));
    let tmp_str = tmp_out.to_string_lossy().to_string();

    let result = run_osascript_jxa_bounded(MACOS_PASTEBOARD_READ_JXA, &[&tmp_str], 4);
    let payload = match result.as_deref() {
        Some(line) if line.starts_with("FILES:") => {
            let paths: Vec<PathBuf> = line["FILES:".len()..]
                .lines()
                .map(str::trim)
                .filter(|p| !p.is_empty())
                .map(PathBuf::from)
                .filter(|p| p.is_file())
                .collect();
            if paths.is_empty() {
                None
            } else {
                Some(ClipboardAssetPayload::Files(paths))
            }
        }
        Some(line) if line.starts_with("PNG:") => {
            let fname_raw = line["PNG:".len()..].trim();
            let filename = (!fname_raw.is_empty()).then(|| fname_raw.to_string());
            std::fs::read(&tmp_out)
                .ok()
                .filter(|b| !b.is_empty() && b.len() <= MAX_CLIPBOARD_IMAGE_BYTES)
                .map(|bytes| {
                    ClipboardAssetPayload::Image(ClipboardImagePayload {
                        bytes,
                        mime: "image/png".into(),
                        filename,
                    })
                })
        }
        Some(line) if line.starts_with("JPG:") => {
            let fname_raw = line["JPG:".len()..].trim();
            let filename = (!fname_raw.is_empty()).then(|| fname_raw.to_string());
            std::fs::read(&tmp_out)
                .ok()
                .filter(|b| !b.is_empty() && b.len() <= MAX_CLIPBOARD_IMAGE_BYTES)
                .map(|bytes| {
                    ClipboardAssetPayload::Image(ClipboardImagePayload {
                        bytes,
                        mime: "image/jpeg".into(),
                        filename,
                    })
                })
        }
        _ => None,
    };

    let _ = std::fs::remove_file(&tmp_out);
    payload
}

#[cfg(all(target_os = "macos", not(test)))]
fn read_macos_pasteboard_image() -> Option<ClipboardImagePayload> {
    match read_macos_pasteboard_asset()? {
        ClipboardAssetPayload::Image(img) => Some(img),
        ClipboardAssetPayload::Files(paths) => paths
            .into_iter()
            .find(|p| is_pasteable_image_extension(&p.to_string_lossy()))
            .and_then(|p| read_local_image_payload(&p)),
    }
}

#[cfg(all(target_os = "windows", not(test)))]
fn read_windows_clipboard_asset() -> Option<ClipboardAssetPayload> {
    let mut cmd = std::process::Command::new("powershell");
    cmd.args([
        "-NoProfile",
        "-NonInteractive",
        "-Command",
        "Get-Clipboard -Format FileDropList | ForEach-Object { $_.FullName }",
    ]);
    if let Some(stdout) = run_command_bounded(&mut cmd, 3) {
        let text = String::from_utf8_lossy(&stdout);
        let paths: Vec<PathBuf> = text
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .map(PathBuf::from)
            .filter(|p| p.is_file())
            .collect();
        if !paths.is_empty() {
            return Some(ClipboardAssetPayload::Files(paths));
        }
    }

    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let seq = PASTE_SEQ.fetch_add(1, Ordering::Relaxed);
    let tmp_out = std::env::temp_dir().join(format!(
        "eigna-win-clip-{}-{ts}-{seq}.png",
        std::process::id()
    ));
    let escaped = tmp_out.to_string_lossy().replace('\'', "''");
    let script = format!(
        "$img = Get-Clipboard -Format Image; if ($null -ne $img) {{ $img.Save('{escaped}', [System.Drawing.Imaging.ImageFormat]::Png); Write-Output 'OK' }}"
    );
    let mut img_cmd = std::process::Command::new("powershell");
    img_cmd.args(["-NoProfile", "-NonInteractive", "-Command", &script]);
    let res = run_command_bounded(&mut img_cmd, 4).and_then(|out| {
        if String::from_utf8_lossy(&out).trim() != "OK" {
            return None;
        }
        std::fs::read(&tmp_out)
            .ok()
            .filter(|b| !b.is_empty() && b.len() <= MAX_CLIPBOARD_IMAGE_BYTES)
            .map(|bytes| {
                ClipboardAssetPayload::Image(ClipboardImagePayload {
                    bytes,
                    mime: "image/png".into(),
                    filename: None,
                })
            })
    });
    let _ = std::fs::remove_file(&tmp_out);
    res
}

#[cfg(all(target_os = "linux", not(test)))]
fn read_linux_clipboard_asset() -> Option<ClipboardAssetPayload> {
    for (bin, args) in [
        ("wl-paste", &["--no-newline", "--type", "text/uri-list"][..]),
        (
            "xclip",
            &["-o", "-selection", "clipboard", "-t", "text/uri-list"][..],
        ),
    ] {
        let mut cmd = std::process::Command::new(bin);
        cmd.args(args);
        if let Some(stdout) = run_command_bounded(&mut cmd, 2) {
            let text = String::from_utf8_lossy(&stdout);
            let paths = parse_local_asset_paths(&text);
            if !paths.is_empty() {
                return Some(ClipboardAssetPayload::Files(paths));
            }
        }
    }
    for (bin, args) in [
        ("wl-paste", &["--type", "image/png"][..]),
        (
            "xclip",
            &["-o", "-selection", "clipboard", "-t", "image/png"][..],
        ),
    ] {
        let mut cmd = std::process::Command::new(bin);
        cmd.args(args);
        if let Some(bytes) = run_command_bounded(&mut cmd, 3) {
            if !bytes.is_empty()
                && bytes.len() <= MAX_CLIPBOARD_IMAGE_BYTES
                && detect_image_mime_from_bytes(&bytes).is_some()
            {
                return Some(ClipboardAssetPayload::Image(ClipboardImagePayload {
                    bytes,
                    mime: "image/png".into(),
                    filename: None,
                }));
            }
        }
    }
    None
}

#[cfg(all(target_os = "macos", not(test)))]
fn convert_macos_image_to_png(raw_bytes: &[u8]) -> Result<Vec<u8>, String> {
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let seq = PASTE_SEQ.fetch_add(1, Ordering::Relaxed);
    let tmp_in = std::env::temp_dir().join(format!(
        "eigna-img-in-{}-{ts}-{seq}.bin",
        std::process::id()
    ));
    let tmp_out = std::env::temp_dir().join(format!(
        "eigna-img-out-{}-{ts}-{seq}.png",
        std::process::id()
    ));
    std::fs::write(&tmp_in, raw_bytes)
        .map_err(|err| format!("Could not stage image for conversion: {err}"))?;
    let res = match convert_macos_file_to_png_via_sips(&tmp_in) {
        Ok(bytes) => Ok(bytes),
        Err(_) => {
            let in_str = tmp_in.to_string_lossy().to_string();
            let out_str = tmp_out.to_string_lossy().to_string();
            let status =
                run_osascript_jxa_bounded(MACOS_CONVERT_TO_PNG_JXA, &[&in_str, &out_str], 6);
            if status.as_deref() == Some("OK") {
                std::fs::read(&tmp_out)
                    .map_err(|err| format!("Could not read converted PNG: {err}"))
            } else {
                Err("Could not convert image to PNG.".into())
            }
        }
    };
    let _ = std::fs::remove_file(&tmp_in);
    let _ = std::fs::remove_file(&tmp_out);
    res
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{Image as GpuiImage, ImageFormat as GpuiImageFormat};

    fn make_mock_png(width: u32, height: u32) -> Vec<u8> {
        let img = image::RgbaImage::from_fn(width, height, |x, y| {
            image::Rgba([(x % 256) as u8, (y % 256) as u8, 128, 255])
        });
        let mut out = Vec::new();
        image::DynamicImage::ImageRgba8(img)
            .write_to(&mut Cursor::new(&mut out), image::ImageFormat::Png)
            .expect("encode mock png");
        out
    }

    fn make_mock_jpeg(width: u32, height: u32) -> Vec<u8> {
        let img = image::RgbImage::from_fn(width, height, |x, y| {
            image::Rgb([(x % 256) as u8, (y % 256) as u8, 96])
        });
        let mut out = Vec::new();
        let mut enc = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 85);
        enc.encode(
            img.as_raw(),
            img.width(),
            img.height(),
            image::ExtendedColorType::Rgb8,
        )
        .expect("encode mock jpeg");
        out
    }

    #[test]
    fn extracts_clipboard_image_from_gpui_item_and_ignores_plain_text() {
        let png = make_mock_png(32, 24);
        let gpui_img = GpuiImage::from_bytes(GpuiImageFormat::Png, png.clone());
        let item = ClipboardItem::new_image(&gpui_img);

        let extracted = extract_clipboard_image_from_gpui(&item).expect("image payload");
        assert_eq!(extracted.bytes, png);
        assert_eq!(extracted.mime, "image/png");
        assert_eq!(extracted.filename, None);

        let text_item =
            ClipboardItem::new_string("Generate a video of Maya walking through Zurich".into());
        assert!(extract_clipboard_image_from_gpui(&text_item).is_none());
        assert!(read_clipboard_image_bytes(Some(&text_item)).is_none());
    }

    #[test]
    fn prepares_and_saves_png_and_jpeg_pasted_images_with_clean_base64() {
        let dir =
            std::env::temp_dir().join(format!("eigna-clipboard-media-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);

        let png = make_mock_png(64, 48);
        let prepared =
            prepare_and_save_pasted_image(&png, Some("image/png"), None, &dir).expect("save png");
        assert!(prepared.path.exists());
        assert_eq!(prepared.mime, "image/png");
        assert_eq!(prepared.width, 64);
        assert_eq!(prepared.height, 48);
        assert!(prepared.filename.starts_with("pasted-"));
        assert!(prepared.filename.ends_with(".png"));
        assert!(!prepared.reference_image_b64.starts_with("data:"));
        assert_eq!(
            base64::engine::general_purpose::STANDARD
                .decode(&prepared.reference_image_b64)
                .expect("valid b64"),
            png
        );
        assert_eq!(
            composer_image_display_label(&prepared.filename),
            "Clipboard image"
        );

        let jpg = make_mock_jpeg(80, 60);
        let prepared_jpg =
            prepare_and_save_pasted_image(&jpg, Some("image/jpeg"), Some("portrait.jpg"), &dir)
                .expect("save jpg");
        assert!(prepared_jpg.path.exists());
        assert_eq!(prepared_jpg.mime, "image/jpeg");
        assert_eq!(prepared_jpg.filename, "portrait.jpg");
        assert_eq!(composer_image_display_label("portrait.jpg"), "portrait.jpg");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn downscales_images_larger_than_2048px_preserving_aspect_ratio() {
        let wide_png = make_mock_png(2400, 1200);
        let normalized =
            normalize_clipboard_image(&wide_png, Some("image/png")).expect("downscale wide image");
        assert_eq!(normalized.width, 2048);
        assert_eq!(normalized.height, 1024);
        assert!(normalized.bytes.len() <= MAX_PREVIEW_IMAGE_BYTES);
    }

    #[test]
    fn rejects_empty_corrupt_and_oversized_clipboard_payloads() {
        assert!(normalize_clipboard_image(&[], Some("image/png")).is_err());
        assert!(normalize_clipboard_image(b"not-an-image", Some("image/png")).is_err());
        let oversized = vec![0u8; MAX_CLIPBOARD_IMAGE_BYTES + 1];
        let err = normalize_clipboard_image(&oversized, Some("image/png")).unwrap_err();
        assert!(err.contains("16 MiB"));
    }

    #[test]
    fn detects_local_image_paths_file_urls_and_strips_data_uri_prefix() {
        let dir =
            std::env::temp_dir().join(format!("eigna-clipboard-path-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let img_path = dir.join("studio photo.png");
        std::fs::write(&img_path, make_mock_png(16, 16)).unwrap();

        assert_eq!(
            parse_local_image_path(&img_path.to_string_lossy()),
            Some(img_path.clone())
        );
        let file_url = format!("file://{}", img_path.to_string_lossy().replace(' ', "%20"));
        assert_eq!(parse_local_image_path(&file_url), Some(img_path.clone()));
        assert!(is_windows_absolute_path(r"C:\Users\demo\studio photo.png"));
        assert!(is_windows_absolute_path("C:/Users/demo/studio photo.png"));
        assert!(is_windows_absolute_path(r"\\server\share\studio.png"));
        assert!(!is_windows_absolute_path("relative/studio.png"));
        assert!(parse_local_image_path("/nonexistent/portrait.png").is_none());
        assert!(looks_like_image_filename_or_url("portrait.jpg"));
        assert!(!looks_like_image_filename_or_url(
            "Generate a video of Maya walking through Zurich"
        ));
        assert_eq!(
            strip_base64_data_uri_prefix("data:image/png;base64,iVBORw0KGgo="),
            "iVBORw0KGgo="
        );
        assert_eq!(
            strip_base64_data_uri_prefix("  iVBORw0KGgo=  "),
            "iVBORw0KGgo="
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn classifies_dropped_paths_for_apple_images_videos_files_and_directories() {
        let dir =
            std::env::temp_dir().join(format!("eigna-drop-classify-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let nested_dir = dir.join("folder.png");
        std::fs::create_dir_all(&nested_dir).unwrap();

        let cases = [
            ("photo.heic", DroppedFileKind::Image),
            ("photo.heif", DroppedFileKind::Image),
            ("shot.png", DroppedFileKind::Image),
            ("portrait.jpg", DroppedFileKind::Image),
            ("banner.webp", DroppedFileKind::Image),
            ("scan.tiff", DroppedFileKind::Image),
            ("scan2.tif", DroppedFileKind::Image),
            ("IMG_001.HEIC", DroppedFileKind::Image),
            ("SCREENSHOT.PNG", DroppedFileKind::Image),
            ("clip.mp4", DroppedFileKind::Video),
            ("capture.mov", DroppedFileKind::Video),
            ("iphone.m4v", DroppedFileKind::Video),
            ("web.webm", DroppedFileKind::Video),
            ("brief.pdf", DroppedFileKind::Other),
            ("notes.md", DroppedFileKind::Other),
        ];

        for (name, expected) in cases {
            let file_path = dir.join(name);
            std::fs::write(&file_path, b"mock").unwrap();
            assert_eq!(
                classify_dropped_path(&file_path),
                expected,
                "unexpected classification for {name}"
            );
        }

        assert_eq!(
            classify_dropped_path(&nested_dir),
            DroppedFileKind::Unsupported
        );
        assert_eq!(
            classify_dropped_path(&dir.join("missing.png")),
            DroppedFileKind::Unsupported
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn loads_and_prepares_dropped_image_and_stages_preview_state() {
        let root =
            std::env::temp_dir().join(format!("eigna-drop-image-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let src_dir = root.join("src");
        let attach_dir = root.join("attachments");
        std::fs::create_dir_all(&src_dir).unwrap();

        let png = make_mock_png(96, 64);
        let dropped_file = src_dir.join("Screenshot 2026.PNG");
        std::fs::write(&dropped_file, &png).unwrap();

        let prepared =
            load_and_prepare_dropped_image(&dropped_file, &attach_dir).expect("prepare drop");
        assert!(prepared.path.exists());
        assert_eq!(prepared.filename, "Screenshot 2026.PNG");
        assert_eq!(prepared.mime, "image/png");
        assert_eq!(prepared.width, 96);
        assert_eq!(prepared.height, 64);
        assert!(!prepared.reference_image_b64.starts_with("data:"));
        assert_eq!(
            base64::engine::general_purpose::STANDARD
                .decode(&prepared.reference_image_b64)
                .expect("decode b64"),
            png
        );

        let mut state = crate::state::AppState::bootstrap();
        let caps = crate::engines::capabilities_for_model(
            crate::engines::EngineKind::Eigna,
            "video-studio",
        );
        let expected_path = prepared.path.clone();
        let expected_b64 = prepared.reference_image_b64.clone();
        state.stage_pasted_image(prepared, &caps);
        assert_eq!(state.ref_image_path.as_ref(), Some(&expected_path));
        assert_eq!(state.ref_image_name.as_deref(), Some("Screenshot 2026.PNG"));
        assert_eq!(state.ref_image_b64.as_deref(), Some(expected_b64.as_str()));
        assert!(state.composer_notice.is_none());

        // Rejects directory as dropped image.
        assert!(load_and_prepare_dropped_image(&src_dir, &attach_dir).is_err());

        // Loads valid dropped MP4 video cleanly.
        let vid_path = src_dir.join("drive.mov");
        let mp4_bytes = b"\x00\x00\x00\x1cftypqt  \x00\x00\x02\x00qt  ";
        std::fs::write(&vid_path, mp4_bytes).unwrap();
        let vid = load_dropped_video(&vid_path).expect("load dropped video");
        assert_eq!(vid.filename, "drive.mov");
        assert_eq!(
            base64::engine::general_purpose::STANDARD
                .decode(&vid.reference_video_b64)
                .expect("decode video b64"),
            mp4_bytes
        );

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn classifies_all_four_clipboard_asset_kinds_and_formats_preview_metadata() {
        assert_eq!(
            classify_clipboard_asset_extension("hero.png"),
            ClipboardAssetKind::Image
        );
        assert_eq!(
            classify_clipboard_asset_extension("/tmp/photo.HEIC?v=1"),
            ClipboardAssetKind::Image
        );
        assert_eq!(
            classify_clipboard_asset_extension("demo.mp4"),
            ClipboardAssetKind::Video
        );
        assert_eq!(
            classify_clipboard_asset_extension("screen.mkv"),
            ClipboardAssetKind::Video
        );
        assert_eq!(
            classify_clipboard_asset_extension("voice-note.mp3"),
            ClipboardAssetKind::Audio
        );
        assert_eq!(
            classify_clipboard_asset_extension("podcast.flac"),
            ClipboardAssetKind::Audio
        );
        assert_eq!(
            classify_clipboard_asset_extension("quarterly.pdf"),
            ClipboardAssetKind::Document
        );
        assert_eq!(
            classify_clipboard_asset_extension("budget.xlsx"),
            ClipboardAssetKind::Document
        );

        assert_eq!(asset_badge_label("quarterly.pdf"), "PDF");
        assert_eq!(asset_badge_label("deck.pptx"), "PPTX");
        assert_eq!(asset_badge_label("README"), "FILE");

        assert_eq!(format_human_byte_size(512), "512 B");
        assert_eq!(format_human_byte_size(1536), "1.5 KB");
        assert_eq!(format_human_byte_size(240 * 1024), "240 KB");
        assert_eq!(
            format_human_byte_size(3 * 1024 * 1024 + 512 * 1024),
            "3.5 MB"
        );
    }

    #[test]
    fn parses_file_uri_lists_with_percent_decoding_comments_and_windows_paths() {
        let uri_list = "# KDE/GTK clipboard list\nfile:///Users/omar/My%20Docs/q4%20report.pdf\nfile://localhost/tmp/voice%20memo.m4a\n\n";
        let parsed = parse_clipboard_file_uri_list(uri_list);
        assert_eq!(
            parsed,
            vec![
                "/Users/omar/My Docs/q4 report.pdf".to_string(),
                "/tmp/voice memo.m4a".to_string(),
            ]
        );

        assert_eq!(
            parse_clipboard_file_uri_str("file:///C:/Users/Omar/Videos/demo%20cut.mp4"),
            Some("C:/Users/Omar/Videos/demo cut.mp4".to_string())
        );
        assert_eq!(
            parse_clipboard_file_uri_str(r"file://C:\Users\Omar\Documents\q4%20report.pdf"),
            Some(r"C:\Users\Omar\Documents\q4 report.pdf".to_string())
        );
        assert_eq!(
            parse_clipboard_file_uri_str(r"C:\Users\Omar\Documents\spec.docx"),
            Some(r"C:\Users\Omar\Documents\spec.docx".to_string())
        );

        // Plain prose must never be misclassified as a file list.
        assert!(parse_clipboard_file_uri_list("Please summarize quarterly.pdf for me").is_empty());
        assert!(looks_like_clipboard_asset_filename_list(
            "quarterly.pdf\nvoice.mp3"
        ));
        assert!(!looks_like_clipboard_asset_filename_list(
            "Hello world, how are you?"
        ));
    }

    #[test]
    fn read_clipboard_asset_ingests_gpui_image_and_existing_local_files() {
        let png = make_mock_png(24, 24);
        let gpui_img = GpuiImage::from_bytes(GpuiImageFormat::Png, png.clone());
        let img_item = ClipboardItem::new_image(&gpui_img);
        match read_clipboard_asset(Some(&img_item)) {
            Some(ClipboardAssetPayload::Image(p)) => assert_eq!(p.bytes, png),
            other => panic!("expected image payload, got {other:?}"),
        }

        let root = std::env::temp_dir().join(format!("eigna-clip-assets-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let pdf_path = root.join("q4 report.pdf");
        let mp3_path = root.join("memo.mp3");
        std::fs::write(&pdf_path, b"%PDF-1.4\nhello").unwrap();
        std::fs::write(&mp3_path, b"ID3\x03\x00\x00\x00\x00\x00\x00").unwrap();

        let uri_text = format!(
            "file://{}\nfile://{}",
            pdf_path.to_string_lossy().replace(' ', "%20"),
            mp3_path.to_string_lossy()
        );
        let files_item = ClipboardItem::new_string(uri_text);
        match read_clipboard_asset(Some(&files_item)) {
            Some(ClipboardAssetPayload::Files(paths)) => {
                assert_eq!(paths, vec![pdf_path.clone(), mp3_path.clone()]);
            }
            other => panic!("expected files payload, got {other:?}"),
        }

        let _ = std::fs::remove_dir_all(&root);
    }
}
